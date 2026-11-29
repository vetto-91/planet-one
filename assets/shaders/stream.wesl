// Acqua del ruscello (estensione del materiale standard): scorre verso valle e fa schiuma.
// - in.uv.x va da 0 a 1 fra le due sponde (oltre, la «gonna» che scende sotto la sponda);
//   in.uv.y è la distanza lungo il ruscello diviso 3 (in metri: uv.y * 3).
// - in.uv_b.x è la schiuma data dalla pendenza (0 in piano, 1 nelle rapide); in.uv_b.y = 1 sul
//   laghetto, dove non c'è schiuma di sponda.
// - params.x è la velocità della corrente (0 con le onde spente: l'acqua resta ferma),
//   params.y quanta schiuma c'è nelle rapide.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> params: vec4<f32>;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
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
        rapids = in.uv_b.x;
        lake = in.uv_b.y;
    }
    let t = globals.time * params.x;
    let across = in.uv.x;
    let along = in.uv.y * 3.0;
    // Strisce lunghe e ondulate nel verso della corrente, che scendono a valle: tre ottave di
    // rumore, con il traverso piegato da un'onda lenta perché le celle non si vedano a gradini.
    let wave = sin(along * 0.9 + across * 2.0) * 0.6;
    let p = vec2<f32>(across * 9.0 + wave, along * 0.35 - t * 1.6);
    let streak = noise(p) * 0.5
        + noise(p * 2.03 + vec2<f32>(5.2, -t * 0.6)) * 0.3
        + noise(p * 4.1 + vec2<f32>(1.7, -t * 1.1)) * 0.2;
    // Nelle rapide la schiuma copre al massimo un terzo dell'acqua, con il bordo sfumato.
    let cut = 1.0 - 0.36 * clamp(rapids * params.y, 0.0, 1.0);
    var foam = smoothstep(cut - 0.06, cut + 0.18, streak) * step(0.01, rapids);
    // Un filo di schiuma lungo le sponde, anche in piano (non sul laghetto).
    let edge = 1.0 - smoothstep(0.0, 0.06, min(across, 1.0 - across));
    foam = max(foam, edge * (1.0 - lake) * smoothstep(0.4, 0.75, streak) * 0.5);

    let white = vec4<f32>(0.86, 0.91, 0.93, 0.95);
    pbr_input.material.base_color = mix(pbr_input.material.base_color, white, foam * 0.6);
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.9, foam);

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
