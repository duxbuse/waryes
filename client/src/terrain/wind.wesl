import bevy_pbr::render::{
    mesh_functions,
    view_transformations::position_world_to_clip,
};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> metres: f32;

// Match the wind over the water. A broad gust travels along the valley,
// with a slower crosswind breaking up its leading edge.
const along = vec2<f32>(0.54, 0.84);
const across = vec2<f32>(-0.84, 0.54);

fn gust(p: vec2<f32>, t: f32) -> f32 {
    let x = dot(p, along);
    let z = dot(p, across);
    let front = 0.135 * x - 1.21 * t + 1.1 * sin(z * 0.13 + t * 0.33);
    return 0.48 + 0.38 * sin(front) + 0.23 * sin(0.23 * x + 0.10 * z - 1.91 * t);
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let id = input.instance_index;
    let v = decompress_vertex(input, id);
    let transform = mesh_functions::get_world_from_local(id);
    let rest = mesh_functions::mesh_position_local_to_world(transform, vec4<f32>(v.position, 1.0));
    let tag = mesh_functions::get_tag(id);
    let field = v.color.a <= 0.0;
    let height = v.color.a - 1.0;
    var position = rest;
    var light = 1.0;
    if tag != 0u && !field && height != 0.0 {
        let strength = f32(tag >> 24u) / 255.0;
        let t = f32(tag & 0x00ffffffu) / 256.0;
        let p = rest.xz * metres;
        let grass = height < 0.0;
        let flutter = sin(dot(p, vec2<f32>(0.67, 0.39)) - t * select(2.6, 5.3, grass));
        let flex = gust(p, t) + select(0.09, 0.24, grass) * flutter;
        let drag = strength * flex * select(0.051, 0.33, grass);
        let sideways = 0.28 * sin(dot(p, across) * 0.23 + t * 1.42);
        let bend = drag * (along + across * sideways);
        // Tilt stems around the root and shorten their vertical projection.
        position += abs(height) * vec4<f32>(bend.x, -0.5 * dot(bend, bend), bend.y, 0.0);
        light += drag * select(0.72, 0.48, grass);
    }
    out.world_position = position;
    out.position = position_world_to_clip(position.xyz);
    out.color = vec4<f32>(v.color.rgb * light, select(1.0, v.color.a, field));
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, id);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = id;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    return out;
}

@if(!PREPASS_PIPELINE)
// Short groups of blades seen from above. Each root is fixed in world
// space. Only the tip leans, and details fade below a pixel in width.
fn blades(p: vec2<f32>, tilt: f32) -> f32 {
    let grid = vec2<f32>(dot(p, across) * 6.8, dot(p, along) * 3.1);
    let cell = floor(grid);
    var seed = fract(cell.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    seed += dot(seed, seed.yzx + 33.33);
    let random = fract((seed.xx + seed.yz) * seed.zy);
    let local = fract(grid) - 0.5;
    let length = 0.25 + random.x * 0.24;
    let lean = (random.y - 0.5) * 0.82 + 0.39 * tilt;
    let x = local.x - lean * local.y;
    let d = vec2<f32>(x * 5.8, local.y / length);
    return (random.x - 0.35) * (1.0 - smoothstep(0.1, 1.0, dot(d, d)));
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(v, front);
    var colour = surface.material.base_color.rgb;
    let tag = mesh_functions::get_tag(v.instance_index);
    let pixel = length(fwidth(v.world_position.xz)) * metres;
    if tag != 0u && v.color.a <= 0.0 {
        // On continuous pasture, let the grass turn in patches. Leave
        // plough lines, the field boundary and the ground itself in place.
        let p = v.world_position.xz * metres;
        let t = f32(tag & 0x00ffffffu) / 256.0;
        let strength = f32(tag >> 24u) / 255.0;
        let ripple = sin(dot(p, along) * 0.89 - t * 4.4 + 1.5 * sin(dot(p, across) * 0.48));
        let tilt = gust(p, t) + 0.12 * ripple;
        var turning = (smoothstep(0.36, 1.1, tilt) - 0.3) * 0.135;
        if v.color.a < 0.0 {
            let grassy = smoothstep(0.0, 0.38, 1.0 - v.color.b / max(v.color.g, 0.001));
            let detail = 1.0 - smoothstep(0.06, 0.32, pixel);
            if detail > 0.0 {
                turning += detail * (blades(p, tilt) + blades(p.yx + 19.7, tilt) * 0.56) * 0.46;
            }
            turning *= grassy;
        }
        colour *= 1.0 + strength * turning;
    }
    surface.material.base_color = vec4<f32>(colour, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
