// Fumo volumetrico morbido per camini, stufe, falò e forgia:
// - decadimento radiale morbido sul bordo (niente sagome sferiche o bande di Mach);
// - turbolenza FBM 3D animata in spazio mondo che scolpisce sbuffi e volute;
// - illuminazione PBR reale (sole, luna, nebbia, bagliore di falò e forgia) con
//   auto-ombreggiatura soffice tra la sommità e la pancia della nuvola.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

// params.x = frequenza turbolenza 3D, params.y = morbidezza bordo,
// params.z = contrasto volute, params.w = riverbero caldo di brace dal basso.
@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> params: vec4<f32>;

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yxz + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);

    let n000 = hash3(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash3(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash3(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash3(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash3(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash3(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash3(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash3(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    var q = p;
    var s = 0.52 * noise3(q);
    q = q * 2.07 + vec3<f32>(3.1, -1.7, 5.3);
    s += 0.31 * noise3(q);
    q = q * 2.11 + vec3<f32>(-4.2, 2.9, 1.4);
    s += 0.17 * noise3(q);
    return s;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let to_cam = view.world_position - in.world_position.xyz;
    let dist = max(length(to_cam), 0.001);
    let v_dir = to_cam / dist;
    let n_raw = normalize(in.world_normal);

    // Morbidezza radiale: a incidenza radente l'opacità scende sempre a zero senza spigoli.
    let facing = clamp(abs(dot(n_raw, v_dir)), 0.0, 1.0);
    let rim = pow(smoothstep(0.06, 0.80, facing), max(params.y, 1.0));

    let t = globals.time;
    let flow = vec3<f32>(t * 0.22, t * 0.74, t * 0.15);
    let sample_p = in.world_position.xyz * params.x - flow;
    let billow = fbm3(sample_p);
    let eroded = smoothstep(0.16, 0.84, facing * 0.76 + (billow - 0.36) * params.z);
    let near_fade = smoothstep(0.35, 1.35, dist);
    let density = rim * mix(0.48, 1.16, eroded) * near_fade;

    let out_a = clamp(pbr_input.material.base_color.a * density, 0.0, 0.90);
    if out_a < 0.004 {
        discard;
    }

    // Normale soffice da nube per avvolgere la luce del sole, della luna e dei fuochi vicini.
    let eps = 0.24;
    let gx = noise3(sample_p + vec3<f32>(eps, 0.0, 0.0)) - billow;
    let gy = noise3(sample_p + vec3<f32>(0.0, eps, 0.0)) - billow;
    let gz = noise3(sample_p + vec3<f32>(0.0, 0.0, eps)) - billow;
    pbr_input.N = normalize(
        mix(n_raw, vec3<f32>(0.0, 1.0, 0.0), 0.34) + vec3<f32>(gx, gy, gz) * 0.85
    );

    let crown = clamp(n_raw.y * 0.5 + 0.5, 0.0, 1.0);
    let shade = mix(0.72, 1.16, crown * 0.64 + billow * 0.36);
    let rgb = pbr_input.material.base_color.rgb * shade;
    pbr_input.material.base_color = vec4<f32>(rgb, out_a);

    if params.w > 0.001 {
        let under = clamp(-n_raw.y * 0.65 + 0.35, 0.0, 1.0);
        pbr_input.material.emissive = vec4<f32>(
            vec3<f32>(1.15, 0.38, 0.07) * (params.w * under * density),
            1.0,
        );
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
