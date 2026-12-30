// Oscillazione al vento della vegetazione su GPU (chiome di abeti e latifoglie, cespugli, prati
// d'erba alta e fiori): costo CPU zero per vertice, radici e tronchi ancorati al terreno tramite
// il peso locale in `uv_b.x` (0 a terra/tronco, 1 sulle punte) e la fase per pianta in `uv_b.y`.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};

// `(wind_x, wind_z, bend_amp, flutter_amp)`
@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> wind_params: vec4<f32>;

fn wind_offset(world_pos: vec3<f32>, uv_b: vec2<f32>, t: f32) -> vec3<f32> {
    let weight = clamp(uv_b.x, 0.0, 1.0);
    if weight <= 0.001 {
        return vec3<f32>(0.0);
    }
    let phase = uv_b.y * 6.2831853;
    let wv = wind_params.xy;
    let speed = length(wv);
    let dir = select(vec2<f32>(0.93, 0.36), wv / max(speed, 1e-4), speed > 0.02);
    let perp = vec2<f32>(-dir.y, dir.x);

    // Onda di raffica che viaggia nello spazio mondo lungo la direzione del vento.
    let strength = 0.32 + min(speed, 9.0) * 0.24;
    let freq = 1.05 + min(speed, 9.0) * 0.28;
    let travel = dot(world_pos.xz, dir) * 0.20 + dot(world_pos.xz, perp) * 0.08 - t * freq;
    let gust = 0.56 + 0.44 * sin(travel + phase * 0.4) * cos(travel * 0.61 - phase * 0.7);
    let sway = sin(travel * 1.45 + phase) * 0.62 + sin(t * (freq * 2.15) + phase * 1.7) * 0.38;
    let cross_sway = cos(travel * 1.18 - phase * 1.3) * 0.32;

    // Fremito fine delle foglie e delle punte d'erba.
    let leaf_hash = world_pos.x * 3.7 + world_pos.y * 5.3 + world_pos.z * 4.1 + phase;
    let flutter = vec2<f32>(
        sin(t * (3.6 + speed * 0.55) + leaf_hash),
        cos(t * (4.1 + speed * 0.62) + leaf_hash * 1.23),
    ) * wind_params.w * (0.4 + 0.6 * gust) * strength;

    let bend_mag = wind_params.z * strength * (0.42 * gust + 0.58 * sway * (0.55 + 0.45 * gust));
    let horiz = (dir * bend_mag + perp * (wind_params.z * strength * cross_sway * 0.45) + flutter) * weight;
    // Conservazione approssimata della lunghezza dello stelo/ramo: piegandosi si abbassa leggermente.
    let drop = -min(dot(horiz, horiz) * 1.35, 0.14 * weight);
    return vec3<f32>(horiz.x, drop, horiz.y);
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

    var world_pos = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    var uv_b = vec2<f32>(0.0);
    @if(VERTEX_UVS_B) {
        uv_b = vertex.uv_b;
    }
    let disp = wind_offset(world_pos.xyz, uv_b, globals.time);
    world_pos = vec4<f32>(world_pos.xyz + disp, world_pos.w);

    @if(VERTEX_POSITIONS) {
        out.world_position = world_pos;
        out.position = position_world_to_clip(world_pos.xyz);
    }

    @if(VERTEX_NORMALS) {
        let base_n = mesh_functions::mesh_normal_local_to_world(
            vertex.normal,
            vertex_no_morph.instance_index,
        );
        out.world_normal = normalize(base_n + vec3<f32>(disp.x, 0.0, disp.z) * 0.45);
    }

    @if(VERTEX_UVS_A) {
        out.uv = vertex.uv;
    }
    @if(VERTEX_UVS_B) {
        out.uv_b = vertex.uv_b;
    }
    @if(VERTEX_TANGENTS) {
        out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
            world_from_local,
            vertex.tangent,
            vertex_no_morph.instance_index,
        );
    }
    @if(VERTEX_COLORS) {
        out.color = vertex.color;
    }
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
        out.instance_index = vertex_no_morph.instance_index;
    }
    @if(VISIBILITY_RANGE_DITHER) {
        out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
            vertex_no_morph.instance_index,
            world_from_local[3],
        );
    }
    return out;
}
