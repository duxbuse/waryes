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
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var shingle: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var soil_grain: texture_2d<f32>;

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
        lamp.color = main_pass_post_lighting_processing(surface, surface.material.base_color);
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
        let built = v.uv_b.x > 102.5;
        let paved = abs(v.color.a + 2.0) < 0.1;
        // The region code is shared by each triangle. Street trees, debris
        // and intact buildings retain their separate damage masks.
        if (built || paved) && v.uv_b.y > 0.5 {
            let winter = abs(v.uv_b.y - 3.0) < 0.25;
            let mill = abs(v.uv_b.y - 2.0) < 0.25;
            let fade = 1.0 - smoothstep(0.6, 4.5, finish_pixel);
            let mottling = textureSampleGrad(shingle, turf_sampler, finish_uv / 116.0, finish_dx / 116.0, finish_dy / 116.0).a - 0.5;
            let noise = textureSampleGrad(turf, turf_sampler, finish_uv / 57.0, finish_dx / 57.0, finish_dy / 57.0) - 0.5;
            let grit = 0.69 * noise.g + 0.42 * noise.a + 0.56 * noise.b;
            if paved {
                let cuts = max(joint(finish_uv.x, 4.2, 0.075, finish_pixel), joint(finish_uv.y, 5.5, 0.075, finish_pixel));
                let repair = textureSampleGrad(shingle, turf_sampler, (floor(finish_uv / vec2<f32>(4.2,5.5)) + 0.5) / 32.0,
                    finish_dx / 140.0, finish_dy / 140.0).b - 0.5;
                // Keep the paint continuous where it crosses a slab joint.
                let pigment = 1.0 - smoothstep(0.21, 0.31, v.color.g);
                let concrete = smoothstep(0.064, 0.109, v.color.g) * pigment;
                let stain = smoothstep(-0.15, 0.16, mottling + 0.44 * noise.b);
                let patina = select(vec3<f32>(0.83,0.85,0.86), vec3<f32>(0.91,0.73,0.60), mill);
                colour *= mix(vec3<f32>(1.0), patina, stain);
                let wear = 0.74 * grit + 0.41 * mottling + concrete * (0.28 * repair - 0.29 * cuts);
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
        if v.color.a >= 2.0 && footprint < 0.85 {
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
    if tag != 0u && layer != 2u && v.color.a <= 0.0 && (v.color.a > -1.5 || bank) {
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
            litter = ground_detail(p, dx, dy, 1.0, 0.0);
            let moss = mottle.b * vec3<f32>(0.45, 0.26, -0.14) + 0.58 * mottle.g;
            colour *= max(vec3<f32>(0.24), 1.0 + detail * (litter + moss));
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
