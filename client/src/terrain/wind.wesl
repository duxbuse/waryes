@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;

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
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var turf: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var turf_sampler: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(103) var damage: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> layer: u32; // 0 props, 1 ground and crops, 2 woodland floor, 3 lamps

fn excavated(p: vec2<f32>) -> bool {
    let side = textureDimensions(damage).x;
    let cell = min(vec2<u32>((p / (100.0 * metres) + 0.5) * f32(side)), vec2<u32>(side - 1u));
    var entry = textureLoad(damage, cell, 0);
    loop {
        let offset = p - bitcast<vec2<f32>>(entry.xy);
        if dot(offset, offset) < bitcast<f32>(entry.z) { return true; }
        if entry.w == 0u { break; }
        entry = textureLoad(damage, vec2<u32>(entry.w % side, entry.w / side), 0);
    }
    return false;
}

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
    let field = v.color.a <= 0.0 && layer != 2u;
    let foliage = v.color.a >= 2.0;
    let height = select(v.color.a - 1.0, fract(v.color.a), foliage);
    var position = rest;
    var light = 1.0;
    if tag != 0u && layer != 2u && !field && height != 0.0 {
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
    // A whole tree shares a root. Collapse it in both passes so a felled
    // tree casts no shadow, including on tiles streamed after the strike.
    @if(VERTEX_UVS_B) {
        if v.uv_b.x < 99.0 && excavated(v.uv_b * metres) {
            position = vec4<f32>(0.0, -100.0, 0.0, 1.0);
        }
    }
    out.world_position = position;
    out.position = position_world_to_clip(position.xyz);
    out.color = vec4<f32>(v.color.rgb * light, select(1.0, v.color.a, field));
    if layer == 2u { out.color.a = v.color.a; }
    @if(VERTEX_UVS_B) {
        // Paving in a mixed town mesh clips like ground, without grass detail.
        if v.uv_b.x > 100.5 && !field { out.color.a = -2.0; }
    }
    @if(VERTEX_UVS_A) {
        out.uv = v.uv;
        if foliage {
            // Attach the pattern to the unbent branch, including sloped sides.
            out.uv = rest.xz + rest.y * vec2<f32>(0.37, -0.26);
            out.color.a = floor(v.color.a);
        }
    }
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

// Cut matching holes in the shadow map. Otherwise the former ground
// above a crater leaves the entire floor in permanent shadow.
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(v: VertexOutput) -> FragmentOutput {
    if (layer != 0u || v.color.a < 0.0) && excavated(v.world_position.xz * metres) { discard; }
    var out: FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = v.unclipped_depth;
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(v: VertexOutput) {
    if (layer != 0u || v.color.a < 0.0) && excavated(v.world_position.xz * metres) { discard; }
}

@if(!PREPASS_PIPELINE)
// Sample at two unrelated scales and bearings so the same fans do not
// recur in the same clumps. The texture stores blades, clumps, dry patches
// and grit. Use explicit gradients since only planted triangles sample it.
fn ground_detail(p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, grass: f32, tilt: f32) -> vec3<f32> {
    let turn = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8)) * (1.0 / 67.0);
    let coarse = textureSampleGrad(turf, turf_sampler, turn * p, turn * dx, turn * dy) - 0.5;
    let uv = (p + coarse.b * vec2<f32>(0.63, -0.49)) / 41.0;
    let fine = textureSampleGrad(turf, turf_sampler, uv, dx / 41.0, dy / 41.0) - 0.5;
    let blades = (fine.r + coarse.r * 0.55) * (1.16 + tilt * 0.22);
    let soil = 0.24 * fine.g + 0.17 * coarse.g + 0.3 * fine.a;
    let dry = (fine.b + coarse.b) * vec3<f32>(0.28, 0.13, -0.07);
    return max(vec3<f32>(-0.76), vec3<f32>(soil) + grass * (dry + blades));
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(v, front);
    if layer == 3u {
        var lamp: FragmentOutput;
        lamp.color = main_pass_post_lighting_processing(surface, surface.material.base_color);
        return lamp;
    }
    var colour = surface.material.base_color.rgb;
    let tag = mesh_functions::get_tag(v.instance_index);
    let dx = dpdx(v.world_position.xz) * metres;
    let dy = dpdy(v.world_position.xz) * metres;
    let pixel = max(length(dx), length(dy));
    @if(VERTEX_UVS_A) {
        // Use the filtered clump and stroke channels at leaf scale. Chip
        // away only the very outside of the crown, then fade before it shimmers.
        let uv = v.uv * (metres / 21.0);
        let du = dpdx(uv);
        let dv = dpdy(uv);
        if v.color.a >= 2.0 && pixel < 0.62 {
            let coarse = textureSampleGrad(turf, turf_sampler, uv * 0.27, du * 0.27, dv * 0.27);
            let fine = textureSampleGrad(turf, turf_sampler, uv, du, dv);
            let detail = 1.0 - smoothstep(0.12, 0.62, pixel);
            let leaves = dot(fine.rg - 0.5, vec2<f32>(0.63, 0.85)) + 0.82 * (coarse.g - 0.5);
            let edge = v.color.a - 2.0;
            if edge + 0.025 < detail * (0.06 - leaves * 0.33) {
                discard;
            }
            colour *= max(0.35, 1.0 + detail * leaves);
        }
    }
    if tag != 0u && layer != 2u && v.color.a <= 0.0 && v.color.a > -1.5 {
        // On continuous pasture, let the grass turn in patches. Leave
        // plough lines, the field boundary and the ground itself in place.
        let p = v.world_position.xz * metres;
        let t = f32(tag & 0x00ffffffu) / 256.0;
        let strength = f32(tag >> 24u) / 255.0;
        let ripple = sin(dot(p, along) * 0.89 - t * 4.4 + 1.5 * sin(dot(p, across) * 0.48));
        let tilt = gust(p, t) + 0.12 * ripple;
        let pasture = v.color.a < 0.0;
        let green = smoothstep(0.0, 0.38, 1.0 - v.color.b / max(v.color.g, 0.001));
        let turning = (smoothstep(0.36, 1.1, tilt) - 0.3) * 0.135 * select(1.0, green, pasture);
        let detail = 1.0 - smoothstep(0.18, 1.0, pixel);
        if detail > 0.0 {
            colour *= 1.0 + detail * ground_detail(p, dx, dy, select(0.85, green, pasture), strength * tilt);
        }
        colour *= 1.0 + strength * turning;
    }
    if layer == 2u && surface.material.base_color.a < 0.16 { discard; }
    if (layer != 0u || v.color.a < 0.0) && v.color.a <= 1.0 && excavated(v.world_position.xz * metres) { discard; }
    surface.material.base_color = vec4<f32>(colour, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
