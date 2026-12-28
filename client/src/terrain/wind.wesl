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
    mesh_view_bindings::lights,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> metres: f32;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var turf: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var turf_sampler: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(103) var damage: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> layer: u32; // 0 props, 1 ground and crops, 2 woodland floor, 3 lamps
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var shingle: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var soil_grain: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var crowns: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var trampling: texture_2d<u32>;

// The near field hashes 8 m cells into a 64 x 64 grid. Actual centres
// are in map metres so a hash collision can never repeat a footprint.
fn flattening(p: vec2<f32>) -> vec3<f32> {
    let cell = vec2<i32>(floor(p / 8.0)) & vec2<i32>(63);
    var entry = textureLoad(trampling, cell, 0);
    var push = vec3<f32>(0.0);
    for (var i = 0u; i < 12u && entry.w != 0u; i++) {
        let offset = p - bitcast<vec2<f32>>(entry.xy);
        let axis = unpack2x16snorm(entry.z) * 32.0;
        let length2 = max(dot(axis, axis), 1e-8);
        let delta = offset - axis * clamp(dot(offset, axis) / length2, -1.0, 1.0);
        let radius = f32((entry.w >> 16u) & 255u) / 32.0;
        let strength = f32(entry.w >> 24u) / 255.0;
        let weight = strength * (1.0 - smoothstep(0.26, 1.0, dot(delta, delta) / (radius * radius)));
        if weight > push.z {
            push = vec3<f32>(axis * inverseSqrt(length2) * weight, weight);
        }
        let next = entry.w & 65535u;
        if next == 0u || push.z >= 1.0 { break; }
        entry = textureLoad(trampling, vec2<u32>(next % 64u, next / 64u), 0);
    }
    return push;
}

// As the camera approaches, wind reaches full strength at 31. The
// remaining 32 steps ease individual blades out of the ground.
fn wind_strength(tag: u32) -> f32 {
    return min(1.0, f32(tag >> 26u) / 31.0);
}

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
    // Stand geometry adds four to the usual bend and leaf masks. Fence
    // rails use nine and disappear once their verge fills less than a pixel.
    let fence = v.color.a == 9.0;
    let treetop = v.color.a >= 10.0 && v.color.a < 11.0;
    let tuft = v.color.a >= 11.0;
    let blade = v.color.a >= 12.0;
    let visible = !blade || (tag >> 26u) > 31u;
    let stand = v.color.a >= 4.0 && v.color.a < 9.0;
    let bend_mask = select(v.color.a, v.color.a - 4.0, stand);
    // Both grass meshes store height above the root in the fraction.
    // Convert it back to the same negative bend used for flexible cloth.
    let alpha = select(select(bend_mask, 1.0, fence || treetop), 1.0 - fract(v.color.a), tuft);
    let level = f32((tag >> 20u) & 63u);
    let crown = max(0.0, (level - 32.0) / 31.0);
    var field = alpha <= 0.0 && layer != 2u;
    @if(VERTEX_UVS_B) {
        // Gravel stores ground coverage in alpha, never wind amplitude.
        if v.uv_b.x > 103.5 { field = true; }
    }
    let foliage = alpha >= 2.0;
    let height = select(alpha - 1.0, fract(alpha), foliage);
    var position = rest;
    var light = 1.0;
    var tilt = vec2<f32>(0.0);
    if visible && (tag >> 26u) != 0u && layer != 2u && !field && height != 0.0 {
        let strength = wind_strength(tag);
        let t = f32(tag & 0x000fffffu) / 256.0;
        let p = rest.xz * metres;
        let grass = height < 0.0;
        let flutter = sin(dot(p, vec2<f32>(0.67, 0.39)) - t * select(2.6, 5.3, grass));
        let flex = gust(p, t) + select(0.09, 0.24, grass) * flutter;
        let drag = strength * flex * select(0.051, 0.33, grass);
        let sideways = 0.28 * sin(dot(p, across) * 0.23 + t * 1.42);
        tilt = drag * (along + across * sideways);
        var drop = 0.5 * dot(tilt, tilt);
        @if(VERTEX_UVS_B) {
            if tuft {
                // Sample the root so the whole stalk bends together. The
                // tread lays it along the path and shields it from gusts.
                let track = flattening(v.uv_b * metres);
                tilt = tilt * (1.0 - track.z) + track.xy * 0.81;
                drop = mix(drop, 0.91, track.z);
                light -= 0.24 * track.z;
            }
        }
        position += abs(height) * vec4<f32>(tilt.x, -drop, tilt.y, 0.0);
        light += drag * select(0.72, 0.48, grass);
    }
    // Move between the filtered, resident canopy and individual trees in
    // both passes. Vary the transition by trunk, independent of tile edges.
    if (stand || fence) && crown == 0.0 {
        position = vec4<f32>(0.0, -100.0, 0.0, 1.0);
    }
    @if(VERTEX_UVS_B) {
        if blade {
            let root = vec3<f32>(v.uv_b.x, rest.y + height, v.uv_b.y);
            let growth = max(0.0, (f32(tag >> 26u) - 31.0) / 32.0);
            position = vec4<f32>(mix(root, position.xyz, growth), 1.0);
        }
        if treetop {
            // Keep the branches broad until there is another crown to
            // replace them. Both colour and shadows use the same pivot.
            let root = vec3<f32>(v.uv_b.x, rest.y - (v.color.a - 10.0), v.uv_b.y);
            let amount = min(level / 32.0, 1.0 - smoothstep(0.0, 0.6, crown));
            let spread = smoothstep(0.0, 0.24, amount) * (1.0 - 0.52 * smoothstep(0.0, 0.36, crown));
            position = vec4<f32>(mix(root, rest.xyz, vec3<f32>(spread, amount, spread)), 1.0);
        }
        if stand && crown > 0.0 && crown < 1.0 {
            let root = v.uv_b;
            // Adjacent crowns rise in small groups. Keep a broad silhouette
            // at the transition so the shadow cannot read as a black pin.
            let delay = 0.15 + 0.10 * sin(dot(root, vec2<f32>(11.73, 7.51)))
                + 0.05 * sin(dot(root, vec2<f32>(-5.37, 20.71)));
            let weight = mix(crown, sqrt(crown), 0.62);
            let growth = smoothstep(delay * 0.5, delay + 0.65, weight);
            let base = vec3<f32>(root.x, rest.y - height, root.y);
            let spread = smoothstep(delay * 0.15, 0.22 + delay * 0.44, weight);
            position = vec4<f32>(mix(base, position.xyz, vec3<f32>(spread, growth, spread)), 1.0);
        }
    }
    // A whole tree shares a root. Collapse it in both passes so a felled
    // tree casts no shadow, including on tiles streamed after the strike.
    @if(VERTEX_UVS_B) {
        if visible && v.uv_b.x < 99.0 && excavated(v.uv_b * metres) {
            position = vec4<f32>(0.0, -100.0, 0.0, 1.0);
        }
    }
    out.world_position = position;
    out.position = position_world_to_clip(position.xyz);
    out.color = vec4<f32>(v.color.rgb * light, select(1.0, alpha, field));
    if layer == 2u { out.color.a = alpha; }
    if treetop { out.color.a = 4.0; }
    @if(VERTEX_UVS_B) {
        @if(!PREPASS_PIPELINE) {
            out.uv_b = v.uv_b;
        }
        // Paving in a mixed town mesh clips like ground, without grass detail.
        if v.uv_b.x > 100.5 && v.uv_b.x < 102.5 && !field {
            out.color.a = select(-2.0, 1.5, v.uv_b.x > 101.5);
        }
    }
    @if(VERTEX_UVS_A) {
        out.uv = v.uv;
        if foliage {
            // Attach the pattern to the unbent branch, including sloped sides.
            out.uv = rest.xz + rest.y * vec2<f32>(0.37, -0.26);
            out.color.a = floor(alpha);
        }
    }
    @if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, id);
        if blade {
            let normal = normalize(out.world_normal - vec3<f32>(tilt.x, 0.0, tilt.y) * 0.56);
            out.world_normal = normal;
            out.color.a = 5.0 - height * metres;
        }
    }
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
struct Turf {
    colour: vec3<f32>,
    slope: vec2<f32>,
}

@if(!PREPASS_PIPELINE)
// Sample at two unrelated scales and bearings so the same fans do not
// recur in the same clumps. The texture stores blades, clumps, dry patches
// and grit. Use explicit gradients since only planted triangles sample it.
fn ground_detail(p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, grass: f32, tilt: f32, relief: f32) -> Turf {
    let turn = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8)) * (1.0 / 67.0);
    let coarse = textureSampleGrad(turf, turf_sampler, turn * p, turn * dx, turn * dy) - 0.5;
    let uv = (p + coarse.b * vec2<f32>(0.63, -0.49)) / 41.0;
    let fine = textureSampleGrad(turf, turf_sampler, uv, dx / 41.0, dy / 41.0) - 0.5;
    let blades = (fine.r + coarse.r * 0.55) * (1.16 + tilt * 0.22);
    let soil = 0.24 * fine.g + 0.17 * coarse.g + 0.3 * fine.a;
    let dry = (fine.b + coarse.b) * vec3<f32>(0.28, 0.13, -0.07);
    var colour = vec3<f32>(soil) + grass * (dry + blades);
    var slope = vec2<f32>(0.0);
    if relief > 0.0 {
        // Carry light across the short sward between 3D tufts. Read
        // neighbouring tips about 12 cm away at the very same mip level.
        let x = textureSampleGrad(turf, turf_sampler, uv + vec2<f32>(0.003, 0.0), dx / 41.0, dy / 41.0).rg;
        let z = textureSampleGrad(turf, turf_sampler, uv + vec2<f32>(0.0, 0.003), dx / 41.0, dy / 41.0).rg;
        let height = vec2<f32>(0.56, 0.78);
        let centre = fine.rg + 0.5;
        let rise = vec2<f32>(dot(x - centre, height), dot(z - centre, height));
        // Larger fans occupy the gaps between mesh tufts. Vary their
        // exposure in patches and let only the tips turn with the wind.
        let fan_uv = (p + along * (tilt * 0.12) + across * coarse.b * 0.94) / 116.0;
        let fan = textureSampleGrad(turf, turf_sampler, fan_uv, dx / 116.0, dy / 116.0) - 0.5;
        let cover = smoothstep(-0.32, 0.24, fan.b + 0.61 * coarse.b);
        let straw = vec3<f32>(0.99, 0.87, 0.53) * max(fan.r, 0.0);
        let leaf = vec3<f32>(0.91, 0.78, 0.65) * min(fan.r, 0.0);
        let tips = (straw + leaf) * (0.55 + 1.09 * cover) + fan.g * 0.24;
        colour += relief * (tips + (cover - 0.5) * vec3<f32>(-0.13, 0.035, -0.16));
        let track = flattening(p);
        slope = relief * ((rise + along * (tilt * 0.09)) * (1.0 - track.z) + track.xy * 0.17);
        colour = mix(colour, vec3<f32>(soil * 0.54 - 0.16), relief * track.z);
    }
    return Turf(max(vec3<f32>(-0.76), colour), slope);
}

// Coverage of a joint, filtered over the pixel instead of testing the
// centre. The finish disappears before the joint spacing becomes subpixel.
@if(!PREPASS_PIPELINE)
fn joint(p: f32, span: f32, width: f32, pixel: f32) -> f32 {
    let d = abs(fract(p / span + 0.5) - 0.5) * span;
    let radius = max(width, pixel * 0.7);
    return (1.0 - smoothstep(0.0, radius, d)) * (width / radius)
        * (1.0 - smoothstep(span * 0.25, span * 0.6, pixel));
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(v, front);
    if layer == 3u {
        var lamp: FragmentOutput;
        // Blend tiny lit windows into their facades through sector zoom.
        let footprint = max(length(dpdx(v.world_position.xyz)), length(dpdy(v.world_position.xyz))) * metres;
        let exposure = 1.0 - 0.56 * smoothstep(0.28, 1.65, footprint);
        let lamp_rgb = surface.material.base_color.rgb * exposure;
        lamp.color = main_pass_post_lighting_processing(surface, vec4<f32>(lamp_rgb, 1.0));
        return lamp;
    }
    var colour = surface.material.base_color.rgb;
    let tag = mesh_functions::get_tag(v.instance_index);
    let dx = dpdx(v.world_position.xz) * metres;
    let dy = dpdy(v.world_position.xz) * metres;
    let pixel = max(length(dx), length(dy));
    @if(VERTEX_UVS_B) {
        let xyz = v.world_position.xyz * metres;
        let wall = abs(v.world_normal.x) > abs(v.world_normal.z);
        let finish_uv = select(vec2<f32>(select(xyz.x, xyz.z, wall), xyz.y), xyz.xz, v.world_normal.y > 0.55);
        let finish_dx = dpdx(finish_uv);
        let finish_dy = dpdy(finish_uv);
        let finish_pixel = max(length(finish_dx), length(finish_dy));
        let gravel = v.uv_b.x > 103.5;
        let built = v.uv_b.x > 102.5 && !gravel;
        let paved = abs(v.color.a + 2.0) < 0.1;
        // The region code is shared by each triangle. Street trees, debris
        // and intact buildings retain their separate damage masks.
        if built || paved || gravel {
            let winter = abs(v.uv_b.y - 3.0) < 0.25;
            let mill = abs(v.uv_b.y - 2.0) < 0.25;
            let fade = 1.0 - smoothstep(0.6, 4.5, finish_pixel);
            let mottling = textureSampleGrad(shingle, turf_sampler, finish_uv / 116.0, finish_dx / 116.0, finish_dy / 116.0).a - 0.5;
            let noise = textureSampleGrad(turf, turf_sampler, finish_uv / 57.0, finish_dx / 57.0, finish_dy / 57.0) - 0.5;
            let grit = 0.69 * noise.g + 0.42 * noise.a + 0.56 * noise.b;
            if gravel {
                let grit_uv = finish_uv / 9.0;
                let sand = textureSampleGrad(shingle, turf_sampler, grit_uv, finish_dx / 9.0, finish_dy / 9.0) - 0.5;
                let chips = 0.54 * sand.b + 0.87 * sand.a;
                // Follow the underlying ground through an uneven fringe.
                // Use world-space grain so patches stay fixed as the camera moves.
                let loose = clamp(0.21 + grit * 0.94 + chips * 1.34 + noise.b * 0.5, 0.02, 0.71);
                if v.color.a < fade * loose { discard; }
                colour *= 1.0 + fade * clamp(chips + grit * 0.67 + mottling * 0.31, -0.45, 0.43);
            } else if paved {
                let cuts = max(joint(finish_uv.x, 4.2, 0.075, finish_pixel), joint(finish_uv.y, 5.5, 0.075, finish_pixel));
                let repair = textureSampleGrad(shingle, turf_sampler, (floor(finish_uv / vec2<f32>(4.2,5.5)) + 0.5) / 32.0,
                    finish_dx / 140.0, finish_dy / 140.0).b - 0.5;
                // Keep the paint continuous where it crosses a slab joint.
                let pigment = 1.0 - smoothstep(0.21, 0.31, v.color.g);
                let concrete = smoothstep(0.064, 0.109, v.color.g) * pigment;
                let stain = smoothstep(-0.15, 0.16, mottling + 0.44 * noise.b);
                let patina = select(vec3<f32>(0.83,0.85,0.86), vec3<f32>(0.91,0.73,0.60), mill);
                colour *= mix(vec3<f32>(1.0), patina, stain);
                // Fine aggregate keeps the bitumen distinct from poured slabs at vehicle scale.
                let aggregate = textureSampleGrad(shingle, turf_sampler, finish_uv / 8.0, finish_dx / 8.0, finish_dy / 8.0) - 0.5;
                let bitumen = 0.58 * aggregate.b + 0.73 * aggregate.a;
                let wear = mix(bitumen + grit * 0.26, 0.74 * grit + 0.28 * repair - 0.29 * cuts, concrete)
                    + 0.41 * mottling;
                colour *= 1.0 + fade * clamp(wear, -0.56, 0.52);
                if winter {
                    // Ploughed asphalt remains readable between banks of snow.
                    let drift_scale = vec2<f32>(0.0037, 0.009);
                    let drift = textureSampleGrad(shingle, turf_sampler, finish_uv * drift_scale,
                        finish_dx * drift_scale, finish_dy * drift_scale).a - 0.5;
                    let depth = smoothstep(-0.19, 0.23, drift + 0.22 * mottling + 0.13 * noise.b);
                    let cover = mix(0.036, 0.88, concrete) * (0.57 + 0.43 * depth);
                    colour = mix(colour, vec3<f32>(0.54, 0.64, 0.74) * (1.0 + grit * 0.29 - 0.13 * cuts), cover);
                }
            } else {
                let roof = smoothstep(0.56, 0.9, v.world_normal.y);
                let cold = 1.0 - smoothstep(0.035, 0.069, v.color.g);
                let glass = cold * smoothstep(0.0, 0.015, v.color.b - v.color.r) * (1.0 - roof);
                let vertical = joint(finish_uv.x, 2.3, 0.12, finish_pixel);
                let horizontal = joint(finish_uv.y, 3.4, 0.085, finish_pixel);
                let seam = joint(finish_uv.x, 1.08, 0.052, finish_pixel);
                let plates = max(seam, joint(finish_uv.y, 6.5, 0.062, finish_pixel));
                let streaks = vec2<f32>(0.076, 0.009);
                let runoff = textureSampleGrad(shingle, turf_sampler, finish_uv * streaks, finish_dx * streaks, finish_dy * streaks).a - 0.5;
                colour *= 1.0 + fade * clamp(grit * 0.68 + mottling * 0.53 + 0.65 * runoff
                    - mix(vertical * 0.21 + horizontal * 0.23, plates * 0.33, roof), -0.60, 0.60);
                let sky = vec3<f32>(0.052, 0.115, 0.16) * (1.05 + 0.73 * mottling + noise.b);
                colour = mix(colour, sky * (1.0 - vertical * 0.68), glass * fade);
                surface.material.perceptual_roughness -= 0.47 * glass;
                if winter {
                    let frost = smoothstep(-0.17, 0.22, 0.46 * mottling + 0.16 * noise.b + 0.78 * runoff);
                    // Fresh snow settles on broad neutral roofs. More of
                    // the painted cargo, crane rails and warm glazing shows
                    // through on working surfaces.
                    let spread = max(v.color.r, max(v.color.g, v.color.b)) - min(v.color.r, min(v.color.g, v.color.b));
                    let painted = smoothstep(0.075, 0.16, spread);
                    let machinery = 1.0 - smoothstep(0.044, 0.079, v.color.g);
                    let load = 1.0 - 0.82 * max(painted, machinery);
                    colour = mix(colour, vec3<f32>(0.66, 0.78, 0.87) * (1.0 + 0.27 * grit - 0.17 * plates),
                        roof * (0.58 + 0.36 * frost) * load);
                }
            }
        }
    }
    var rim_grain = 1.0;
    @if(VERTEX_UVS_A) {
        let dx_uv = dpdx(v.uv);
        let dy_uv = dpdy(v.uv);
        if layer == 2u && v.color.a < 1.0 {
            // Both layers use the same rotated scenery coordinates.
            // Only the repeats differ, independent of playable metres.
            let k = 1024.0 / 2300.0;
            rim_grain = textureSampleGrad(soil_grain, turf_sampler, v.uv * k, dx_uv * k, dy_uv * k).r;
        }
        // The clump channel is a height map on the resting branch. Its
        // slopes catch moving sunlight even inside a large smooth crown.
        let uv = v.uv * (metres / 21.0);
        let du = dx_uv * (metres / 21.0);
        let dv = dy_uv * (metres / 21.0);
        let footprint = 21.0 * max(length(du), length(dv));
        if v.color.a > 4.5 {
            // Light filtering through the outer leaves softens the dark
            // side of a tuft when the sun is low. Alpha carries tip height.
            if lights.n_directional_lights > 0u {
                let sun = lights.directional_lights[0].direction_to_light;
                let through = smoothstep(-0.12, 0.52, -dot(surface.N, sun));
                let tip = smoothstep(0.0, 0.48, v.color.a - 5.0);
                colour *= 1.0 + vec3<f32>(1.05, 0.82, 0.34) * (tip * through);
            }
        } else if v.color.a > 3.5 {
            // Light catches small overlapping boughs on the outer tiers.
            let p = v.world_position.xyz * metres;
            let branch = textureSampleGrad(crowns, turf_sampler,
                (p.xz + vec2<f32>(0.34, -0.38) * p.y) / 204.0, dx / 280.0, dy / 280.0);
            let n = branch.rg - 0.5;
            let raised = min(1.0, f32((tag >> 20u) & 63u) / 32.0);
            var light = 1.0;
            if lights.n_directional_lights > 0u {
                light = smoothstep(0.36, 0.88, lights.directional_lights[0].direction_to_light.y);
            }
            let slope = surface.N + vec3<f32>(n.x, 0.0, n.y) * 1.14;
            surface.N = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), slope, raised * (0.12 + 0.88 * light)));
            let leaves = (branch.b - 0.52) * 0.77 + (branch.a - 0.5) * 0.15;
            colour *= 1.0 + leaves * raised;
        } else if v.color.a >= 2.0 && footprint < 0.85 {
            let detail = 1.0 - smoothstep(0.18, 0.85, footprint);
            let q = uv * 0.29;
            let u = du * 0.29;
            let w = dv * 0.29;
            let clump = textureSampleGrad(turf, turf_sampler, q, u, w).g;
            let x = textureSampleGrad(turf, turf_sampler, q + vec2<f32>(0.005, 0.0), u, w).g - clump;
            let z = textureSampleGrad(turf, turf_sampler, q + vec2<f32>(0.0, 0.005), u, w).g - clump;
            let fine = textureSampleGrad(turf, turf_sampler, uv, du, dv) - 0.5;
            let leaves = dot(fine.rg, vec2<f32>(0.92, 1.23)) + 0.94 * (clump - 0.5);
            let edge = v.color.a - 2.0;
            // Avoid single-pixel perforations when a swaying leaf crosses
            // a sample. Large clumps carry the silhouette at a distance.
            let scallop = (clump - 0.5) * 0.57 + (fine.g + 0.36 * fine.r) * 0.28;
            if edge + 0.035 < detail * detail * (0.082 - scallop) {
                discard;
            }
            surface.N = normalize(surface.N - vec3<f32>(x, 0.37 * x - 0.26 * z, z) * (0.78 * detail));
            colour *= max(0.28, 1.0 + detail * (leaves + 0.23 * fine.b));
        }
    }
    let bank = v.color.a < -2.75;
    if (tag >> 26u) != 0u && layer != 2u && v.color.a <= 0.0 && (v.color.a > -1.5 || bank) {
        // On continuous pasture, let the grass turn in patches. Leave
        // plough lines, the field boundary and the ground itself in place.
        let p = v.world_position.xz * metres;
        let t = f32(tag & 0x000fffffu) / 256.0;
        let strength = wind_strength(tag);
        let ripple = sin(dot(p, along) * 0.89 - t * 4.4 + 1.5 * sin(dot(p, across) * 0.48));
        let tilt = gust(p, t) + 0.12 * ripple;
        let pasture = v.color.a < 0.0;
        let green = smoothstep(0.0, 0.38, 1.0 - v.color.b / max(v.color.g, 0.001));
        let turning = (smoothstep(0.36, 1.1, tilt) - 0.3) * 0.135 * select(1.0, green, pasture);
        let detail = 1.0 - smoothstep(0.18, 1.0, pixel);
        if detail > 0.0 {
            let grass = select(0.85, green, pasture);
            let relief = grass * (1.0 - smoothstep(0.13, 0.4, pixel));
            let growth = ground_detail(p, dx, dy, grass, strength * tilt, relief);
            colour *= 1.0 + detail * growth.colour;
            surface.N = normalize(surface.N - vec3<f32>(growth.slope.x, 0.0, growth.slope.y));
        }
        colour *= 1.0 + strength * turning;
    }
    // Bedrock follows the fold of the hill. Break the contour into short
    // ledges with washes of scree below them. The relief texture carries
    // filtered normals as well as height, so fissures average out on zoom.
    if layer == 1u && abs(v.color.a + 1.0) < 0.1 {
        let p = v.world_position.xz * metres;
        let altitude = v.world_position.y * metres;
        let slope = length(v.world_normal.xz);
        let high = smoothstep(160.0, 560.0, altitude);
        let exposure = max(smoothstep(0.09, 0.42, slope), high * 0.77);
        if exposure > 0.0 {
            let wash = textureSampleGrad(shingle, turf_sampler, p / 2140.0, dx / 2140.0, dy / 2140.0).a - 0.5;
            let drift = vec2<f32>(0.42, 0.91) * (altitude + wash * 97.0);
            let beds = textureSampleGrad(shingle, turf_sampler, (p + drift) / 1470.0, dx / 1470.0, dy / 1470.0) - 0.5;
            let seam = sin(altitude * 0.096 + wash * 7.0 + beds.a * 2.3 + dot(p, vec2<f32>(0.007, -0.004)));
            let ledge = smoothstep(0.21, 0.87, seam) * (1.0 - smoothstep(6.0, 18.0, pixel));
            let stone = exposure * smoothstep(-0.15, 0.36, wash + beds.a * 0.68 + ledge * 0.23 + slope * 0.37);
            let flint = mix(colour, vec3<f32>(0.145, 0.154, 0.166), 0.49);
            colour = mix(colour, flint * (0.9 + 0.48 * beds.b + 0.21 * ledge), stone);
            surface.N = normalize(surface.N - vec3<f32>(beds.r, 0.0, beds.g) * (0.52 * stone));
        }
    }
    // Project across the tops and down the sides of the dark, wet slabs.
    let rock_uv = (v.world_position.xz + v.world_position.y * vec2<f32>(0.47, 0.72)) * metres;
    let rx = dpdx(rock_uv);
    let ry = dpdy(rock_uv);
    if abs(v.color.a - 1.5) < 0.1 && pixel < 1.6 {
        // The roof catches mottled verdigris. On the vertical masonry,
        // let rain streak down the faces and collect at the plinth.
        let project = vec2<f32>(0.58, 0.23) * v.world_position.y * metres;
        let wall = v.world_position.xz * metres + project * 0.24;
        let stains = textureSampleGrad(shingle, turf_sampler, wall / 9.0, dx / 9.0, dy / 9.0).a - 0.5;
        let grain = textureSampleGrad(shingle, turf_sampler, rock_uv / 6.0, rx / 6.0, ry / 6.0) - 0.5;
        let patina = smoothstep(0.1, 0.42, 1.0 - v.color.r / max(0.001, v.color.g));
        let detail = 1.0 - smoothstep(0.18, 1.6, pixel);
        let damp = 1.0 - smoothstep(-2.9, -1.2, v.world_position.y * metres + 1.86 * stains);
        let tint = mix(vec3<f32>(0.48), vec3<f32>(0.23, 0.80, 0.73), patina);
        colour *= 1.0 + detail * (stains * tint + grain.b * 0.22 - 0.28 * damp);
        surface.material.perceptual_roughness -= detail * (0.19 * patina + 0.17 * damp);
    }
    if abs(v.color.a + 2.5) < 0.25 {
        let seams = textureSampleGrad(shingle, turf_sampler, rock_uv / 24.0, rx / 24.0, ry / 24.0) - 0.5;
        let chips = textureSampleGrad(shingle, turf_sampler, rock_uv / 7.0, rx / 7.0, ry / 7.0) - 0.5;
        let wet = 1.0 - smoothstep(-3.0, -1.25, v.world_position.y * metres + seams.a * 0.62);
        let mica = max(0.34, 1.10 + 0.64 * chips.b + 0.45 * seams.b + 0.92 * seams.a);
        colour *= vec3<f32>(1.03, 1.02, 0.90) * mica * (1.0 - wet * 0.48);
        let slope = 0.43 * seams.rg + 0.31 * chips.rg;
        surface.N = normalize(surface.N - vec3<f32>(slope.x, 0.0, slope.y));
        surface.material.perceptual_roughness -= wet * 0.38;
    }
    if bank && pixel < 6.0 {
        let p = v.world_position.xz * metres;
        let bed = textureSampleGrad(shingle, turf_sampler, p / 38.0, dx / 38.0, dy / 38.0) - 0.5;
        let grit = textureSampleGrad(shingle, turf_sampler, p / 11.0, dx / 11.0, dy / 11.0) - 0.5;
        let mottle = textureSampleGrad(shingle, turf_sampler, p / 181.0, dx / 181.0, dy / 181.0).a - 0.5;
        let inland = -3.0 - v.color.a;
        let stones = mottle + 0.52 * bed.a + 0.29 * grit.a;
        let shore = (1.0 - smoothstep(1.0, 19.0 + 18.0 * stones, inland))
            * (1.0 - smoothstep(2.0, 6.0, pixel));
        let wet = 1.0 - smoothstep(0.0, 5.0 + 4.0 * stones, inland);
        let light = 1.0 + bed.b * 0.5 + grit.b * 0.84 + grit.a * 0.64;
        let stone = mix(vec3<f32>(0.078, 0.069, 0.045), vec3<f32>(0.36, 0.29, 0.18),
            smoothstep(-0.27, 0.32, stones + 0.39 * bed.b));
        let turf_edge = smoothstep(4.0, 15.0, inland) * (1.0 - smoothstep(21.0, 42.0, inland));
        let cover = smoothstep(-0.21, 0.16, stones + 0.23 * bed.b);
        let peat = mix(vec3<f32>(0.55, 0.72, 0.47), vec3<f32>(1.44, 1.52, 0.94), cover);
        colour *= mix(vec3<f32>(1.0), peat * (1.0 + grit.b * 0.24), turf_edge * (1.0 - smoothstep(1.0, 5.0, pixel)));
        colour = mix(colour, stone * light * (1.0 - 0.54 * wet), shore);
        let slope = (bed.rg + 0.64 * grit.rg) * shore;
        surface.N = normalize(surface.N - vec3<f32>(slope.x, 0.0, slope.y));
        surface.material.perceptual_roughness -= 0.37 * wet * shore;
    }
    if layer == 2u {
        let p = v.world_position.xz * metres;
        var cover = surface.material.base_color.a;
        var litter = vec3<f32>(0.0);
        if pixel < 2.4 {
            let mottle = textureSampleGrad(turf, turf_sampler, p / 77.0, dx / 77.0, dy / 77.0) - 0.5;
            let detail = 1.0 - smoothstep(0.25, 2.4, pixel);
            let rim = 1.0 - smoothstep(0.55, 1.0, v.color.a);
            cover *= 1.0 + detail * rim * (0.73 * mottle.b + 0.58 * mottle.g);
            litter = ground_detail(p, dx, dy, 1.0, 0.0, 0.0).colour;
            let moss = mottle.b * vec3<f32>(0.45, 0.26, -0.14) + 0.58 * mottle.g;
            colour *= max(vec3<f32>(0.24), 1.0 + detail * (litter + moss));
        }
        // At sector scale a single tree covers just two or three pixels.
        // Group their silhouettes while retaining creases and sunlit faces.
        // These repeats are in playable metres and stay fixed on the slope.
        let groups = smoothstep(0.56, 0.98, pixel);
        if groups > 0.0 {
            // Always sample the sector canopy. On approach, add smaller
            // crowns. Far out, switch that second sample to entire stands.
            // Both weights go to zero at the changeover.
            let scale = 1.0 / 844.0;
            let cluster = textureSampleGrad(crowns, turf_sampler, p * scale, dx * scale * 0.78, dy * scale * 0.78);
            let turn = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
            let near = pixel < 2.4;
            let k = select(1.0 / 2390.0, 1.0 / 435.0, near);
            let other = textureSampleGrad(crowns, turf_sampler, turn * p * k, turn * dx * k * 0.78, turn * dy * k * 0.78);
            let weight = select(smoothstep(2.4, 10.0, pixel), 0.72 * (1.0 - smoothstep(1.25, 2.4, pixel)), near);
            let n = mix(cluster.rg - 0.5, transpose(turn) * (other.rg - 0.5), weight);
            let h = mix(cluster.ba, other.ba, weight);
            let vista = smoothstep(3.1, 6.5, length(dx));
            let shade = clamp(1.0 + (h.x - 0.51) * (1.0 + 0.34 * vista) + (h.y - 0.5) * 0.23, 0.37, 1.66);
            let amount = groups * smoothstep(0.03, 0.48, v.color.a);
            // Expose a broken, sunlit silhouette beside clearings. Fade the
            // shadows toward the edge so they never blacken the open ground.
            cover *= 1.0 + groups * (h.x - 0.5) * (1.0 - smoothstep(0.3, 0.9, v.color.a));
            colour *= mix(1.0, shade, amount);
            // At grazing angles a full slope would turn each crown into
            // alternating strips of shadow and orange glare across the trails.
            var relief = 1.65;
            if lights.n_directional_lights > 0u {
                let sun = lights.directional_lights[0].direction_to_light;
                relief = mix(0.26, 1.65 + 0.48 * vista, smoothstep(0.40, 0.82, sun.y));
                if vista > 0.0 {
                    // Compare the height of neighbouring stands towards the sun.
                    let ray = sun.xz * 0.022;
                    let a = textureSampleGrad(crowns, turf_sampler, p * scale + ray, dx * scale, dy * scale).b;
                    let b = textureSampleGrad(crowns, turf_sampler, turn * (p * k + ray), turn * dx * k, turn * dy * k).b;
                    let shade = smoothstep(0.0, 0.32, mix(a, b, weight) - h.x);
                    colour *= 1.0 - 0.40 * shade * vista * amount;
                }
            }
            surface.N = normalize(surface.N + vec3<f32>(n.x, 0.0, n.y) * (relief * amount));
        }
        // Fade to the actual pasture grain and tint along the rim.
        // The floor stays opaque so fog and smoke can sort above it.
        if cover < 0.25 {
            let green = smoothstep(0.0, 0.38, 1.0 - v.color.b / max(v.color.g, 0.001));
            let blades = green * (1.0 - smoothstep(0.18, 1.0, pixel));
            let pasture = v.color.rgb * (1.34 * rim_grain) * (1.0 + blades * litter);
            let shade = smoothstep(0.0, 0.25, cover);
            colour = mix(pasture, colour, shade);
            // Alpha controls exposure, so attenuate radiance only.
            surface.material.emissive *= vec4<f32>(vec3<f32>(shade), 1.0);
        }
    }
    if (layer != 0u || v.color.a < 0.0) && v.color.a <= 1.0 && excavated(v.world_position.xz * metres) { discard; }
    surface.material.base_color = vec4<f32>(colour, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
