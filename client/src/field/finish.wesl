import bevy_pbr::render::{
    view_transformations::{direction_world_to_view, frag_coord_to_uv},
    mesh_functions::{get_tag, get_local_from_world},
    mesh_view_types::RectLight,
    pbr_lighting::{LightingInput, rect_light},
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var wear: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var wear_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var shapes: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var shape_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> yard: vec4<f32>;

struct Finish {
    color: vec3<f32>,
    rough: f32,
    metal: f32,
    emission: vec3<f32>,
}

fn finish(base: vec3<f32>, coating: u32, edge: f32, height: f32, grain: vec4<f32>, pattern: f32) -> Finish {
    if coating == 4u {
        return Finish(base * 0.38, 0.16, 0.1, base * 0.44);
    }
    if coating == 3u {
        return Finish(base, 0.108 + 0.17 * grain.g, 0.43, base * 0.025);
    }
    let steel = coating == 1u;
    let rubber = coating == 2u;
    let dust = saturate((0.88 - height) / 0.84) * grain.g * 0.32;
    let rub = select(0.105 * edge * (1.0 + grain.b) + 0.143 * grain.b, 0.012 * grain.b, rubber);
    var paint = base * (0.72 + 0.54 * grain.r);
    if coating == 6u {
        paint *= 0.67 + pattern * 0.55;
    }
    paint = mix(paint, vec3<f32>(0.42, 0.44, 0.46), rub);
    paint = mix(paint, vec3<f32>(0.19, 0.136, 0.088), dust);
    let rough = select(select(0.48, 0.30, steel), 0.76, rubber) + 0.17 * grain.g;
    return Finish(paint, rough, select(select(0.055, 0.64, steel), 0.0, rubber), vec3<f32>(0.0));
}

// The floor and the preview mesh use the same box in model space. The
// texture stores 4 x 4 tiles per slab, with one tile per distinct pose.
struct Shadow {
    p: vec3<f32>,
    floor: bool,
    side: f32,
    tile: vec3<f32>,
    extent: vec3<f32>,
    to_local: mat3x3<f32>,
}

fn density(box: Shadow, point: vec3<f32>, level: f32) -> f32 {
    // The coarser of the two filtered levels must stay inside this tile.
    let border = min(8.0, exp2(level)) / box.side;
    let uvw = clamp(point + 0.5, vec3<f32>(border), vec3<f32>(1.0 - border));
    let edge = max(max(abs(point.x), abs(point.y)), abs(point.z));
    let a = textureSampleLevel(shapes, shape_sampler, (uvw + box.tile) * box.extent, level).r;
    return a * (1.0 - smoothstep(0.454 - border * 0.5, 0.47 + border, edge));
}

// Wider cones use coarser levels. No per-frame random numbers or temporal
// history: occlusion follows the model, even on a paused turntable.
fn visibility(box: Shadow, direction: vec3<f32>, width: f32) -> f32 {
    let ray = box.to_local * direction;
    if box.floor {
        // Reject rays beyond the cove silhouette before touching the atlas.
        let nearest = box.p + ray * max(0.0, -dot(box.p, ray));
        if dot(nearest, nearest) > 1.0 {
            return 1.0;
        }
    }
    var transmission = 1.0;
    var distance = 0.013;
    let count = select(9, 16, box.floor);
    let growth = select(1.57, 1.29, box.floor);
    let opacity = select(0.80, 0.69, box.floor);
    for (var i = 0; i < count; i++) {
        let pos = box.p + ray * distance;
        let mip = clamp(log2(distance * width * box.side), 0.0, 4.0);
        transmission *= 1.0 - opacity * density(box, pos, mip);
        distance = distance * growth + 0.005;
    }
    return transmission;
}

fn lighting(m: Finish, p: vec3<f32>, eye: vec3<f32>, N: vec3<f32>, f0: f32) -> LightingInput {
    var input: LightingInput;
    input.P = p;
    input.V = eye;
    input.diffuse_color = m.color * (1.0 - m.metal);
    input.metallic = m.metal;
    input.F0_dielectric = vec3<f32>(f0);
    input.F0_metallic = m.color;
    // The LTC tangent basis is undefined at perfectly normal incidence.
    input.layers[0].N = normalize(N + vec3<f32>(0.0001, 0.0, 0.0));
    input.layers[0].NdotV = saturate(dot(N, eye));
    input.layers[0].perceptual_roughness = m.rough;
    return input;
}

fn panel(input: LightingInput, position: vec3<f32>, size: vec2<f32>, energy: vec3<f32>) -> vec3<f32> {
    let axis = normalize(position);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), axis));
    let up = cross(axis, right);
    var lamp = RectLight(vec4<f32>(energy / (3.141593 * size.x * size.y), 1.0), position, size.x, right, size.y, up, 100.0);
    var surface = input;
    return rect_light(&lamp, &surface, true);
}

fn softbox(box: Shadow, input: LightingInput, position: vec3<f32>, size: vec2<f32>, energy: vec3<f32>) -> vec3<f32> {
    let light = panel(input, position, size, energy);
    let offset = position - input.P;
    let cone = clamp(1.04 * sqrt(size.x * size.y) / length(offset), 0.35, 0.92);
    let access = visibility(box, normalize(offset), select(cone, cone * 0.82, box.floor));
    return light * (0.036 + 0.964 * access);
}

fn studio(v: VertexOutput, n: vec3<f32>, finish_data: Finish, id: u32, pixel: vec2<f32>, variation: vec2<f32>) -> vec3<f32> {
    let tag = get_tag(v.instance_index);
    let yaw = f32(tag & 0xfffffu) * (6.2831853 / 1048576.0);
    let studio_scale = f32(tag >> 20u) / 256.0;
    let c = cos(yaw);
    let s = sin(yaw);
    let turn = mat3x3<f32>(vec3<f32>(c, 0.0, -s), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(s, 0.0, c));
    // Studio up is independent of the game's tilted map camera.
    let eye = normalize(vec3<f32>(0.0, 0.5, 1.0));
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let view_up = vec3<f32>(0.0, eye.z, -eye.y);
    var N = normalize(vec3<f32>(n.x, 0.0, 0.0) + n.y * view_up + n.z * eye);
    var p: vec3<f32>;
    var shape: u32;
    var m = finish_data;
    let floor = id == 5u;
    if floor {
        let fit = v.color;
        let area = 1.0 / pixel;
        let scale = min(area.x / fit.x, area.y / fit.y) * 0.91;
        let point = (v.uv - 0.5) * area / scale;
        p = vec3<f32>(point.x, -fit.z / eye.z, (point.y - fit.z) / fit.w);
        N = up;
        m = Finish(vec3<f32>(0.032, 0.049, 0.070), 0.46, 0.0, vec3<f32>(0.0));
        shape = u32(round(v.uv_b.y));
    } else {
        let local = get_local_from_world(v.instance_index) * v.world_position;
        p = turn * local.xyz;
        // A small, filtered micro-normal in object space softens the
        // transition as the reflected panels sweep over the glazing.
        let texture_normal = turn * vec3<f32>(variation.x, variation.y, -variation.x);
        N = normalize(N + texture_normal * select(0.013, 0.041, (id & 7u) == 3u));
        shape = id / 8u - 1u;
    }
    let tile = vec3<f32>(f32(shape % 4u), f32(shape / 4u % 4u), f32(shape / 16u));
    let atlas = vec3<f32>(textureDimensions(shapes, 0));
    let side = atlas.x * 0.25;
    let inv = transpose(turn);
    let bias = select(0.017, 0.0, floor);
    let box = Shadow(inv * (p + N * bias), floor, side, tile, vec3<f32>(side) / atlas, inv);
    let input = lighting(m, p * studio_scale, eye, N, select(0.04, 0.054, floor));

    // Positions, dimensions and power of the four Cycles area lights,
    // rotated into the turntable frame.
    let key = softbox(box, input, vec3<f32>(-4.534, 7.0, 2.906), vec2<f32>(5.0, 3.0), 795.0 * vec3<f32>(1.0, 0.88, 0.72));
    let rim = softbox(box, input, vec3<f32>(-1.221, 4.0, -5.173), vec2<f32>(4.5, 1.25), 945.0 * vec3<f32>(0.57, 0.78, 1.0));
    let edge = softbox(box, input, vec3<f32>(5.580, 2.7, -0.930), vec2<f32>(4.0, 1.8), 600.0 * vec3<f32>(1.0, 0.70, 0.45));
    let fill = softbox(box, input, vec3<f32>(2.557, 2.8, 6.742), vec2<f32>(3.0, 4.0), 415.0 * vec3<f32>(0.77, 0.89, 1.0));

    let ambient = visibility(box, N, 1.15);
    let sky = vec3<f32>(0.235, 0.272, 0.315) * (0.31 + 0.69 * ambient);
    let reflection = reflect(-eye, N);
    let F0 = mix(input.F0_dielectric, m.color, m.metal);
    let indirect = sky * (input.diffuse_color + F0 * smoothstep(-0.22, 0.4, reflection.y));
    // Broad, warm light reflected back from the floor onto the running gear.
    let reflected = (m.color * 0.052 + vec3<f32>(0.0066, 0.006, 0.0055)) * (1.0 - 0.72 * max(0.0, N.y));
    var linear: vec3<f32>;
    if floor {
        // The rough reflection under the vehicle sees the opposite side
        // of the tread, often hidden from a ray to the centre of the lamp.
        let glint = visibility(box, reflection, 0.225);
        let wash = smoothstep(0.08, 0.56, p.z);
        let floor_light = 0.76 * (key + rim * 1.12 + edge * 0.68 + fill + indirect);
        let bounce = vec3<f32>(0.053, 0.062, 0.070) * (0.77 + 0.23 * ambient);
        let sheen = floor_light + wash * vec3<f32>(0.047, 0.058, 0.070);
        // The small-scale contact is independent of the broader reflected
        // silhouette. A raised tread or a hovering aircraft leaves it open.
        let contact = density(box, box.p + up / box.side, 0.75);
        linear = mix(bounce + floor_light * 0.08, sheen, smoothstep(0.02, 0.86, glint))
            * (1.0 - 0.60 * contact);
    } else {
        let glass = (id & 7u) == 3u;
        let irradiance = select(0.83 + 0.19 * saturate(N.y), 0.40, glass);
        linear = irradiance * (key + rim + edge + 0.64 * fill) + indirect + reflected + m.emission;
        let low = 1.0 - smoothstep(0.15, 0.74, v.uv_b.y);
        linear += low * vec3<f32>(0.0075, 0.0065, 0.0055);
    }
    // Approximate the medium-high contrast AgX look before the view transform.
    let chroma = mix(vec3<f32>(dot(linear, vec3<f32>(0.2126, 0.7152, 0.0722))), linear, 1.18);
    return 0.20 * pow(max(chroma / 0.20, vec3<f32>(0.0)), vec3<f32>(1.28));
}

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(v, front);
    var out: FragmentOutput;
    let grain = textureSample(wear, wear_sampler, v.uv);
    let pattern = textureSample(wear, wear_sampler, v.uv * 0.44).a;
    let id = u32(round(v.uv_b.x));
    var coating = id & 7u;
    let pixel = fwidth(v.uv);
    var m = finish(surface.material.base_color.rgb, coating, v.color.a, v.uv_b.y, grain, pattern);
    let normal = surface.N;
    let view_normal = direction_world_to_view(normal);
    let tag = get_tag(v.instance_index);
    // A yard borrows the same shaded meshes as the turntable, but all of
    // them share one outdoor light and one cropped patch of ground.
    let muster = tag == 0x01000000u;
    if muster {
        let uv = frag_coord_to_uv(v.position.xy);
        if any(uv < yard.xy) || any(uv > yard.zw) { discard; }
    } else if id >= 8u || id == 5u {
        let lit = studio(v, view_normal, m, id, pixel, grain.rg - vec2<f32>(0.52, 0.45));
        out.color = main_pass_post_lighting_processing(surface, vec4<f32>(lit, 1.0));
        return out;
    }

    // Wrecks share the lit field meshes. Strip all team paint, glazing
    // and running lights. Chips and torn edges cool from orange to ash.
    let damage = select(tag, 0u, muster);
    if damage != 0u {
        let heat = f32((damage >> 8u) & 255u) / 255.0;
        let breakup = f32((damage >> 16u) & 255u) / 255.0;
        let stain = 0.51 * grain.r + 0.24 * grain.b + 0.25 * pattern;
        var torn = 0.0;
        if breakup > 0.0 {
            // Shear the tail, rotor and wing tips first. Using the same
            // model-space tear on both faces keeps the fuselage solid.
            let local = get_local_from_world(v.instance_index) * v.world_position;
            let strength = clamp(0.56 + 0.16 * local.x - 0.14 * abs(local.z)
                + 0.45 * (stain - 0.4), 0.036, 0.966);
            if strength < breakup {
                discard;
            }
            torn = 0.68 * (1.0 - smoothstep(0.0, 0.087, strength - breakup));
        }
        let seam = saturate(0.41 * v.color.a + 0.66 * grain.b);
        let bare = vec3<f32>(0.23, 0.205, 0.18);
        let carbon = mix(vec3<f32>(0.008, 0.01, 0.013), vec3<f32>(0.118, 0.081, 0.066), stain * stain);
        let glow = torn + heat * (seam * seam + 0.19 * stain);
        m = Finish(mix(carbon, bare, 0.57 * seam), 0.78, 0.31, glow * vec3<f32>(1.06, 0.152, 0.018));
        coating = 1u;
    }

    // The field keeps the map's key light, the shadows of other units
    // and structures, and the colour of the current time of day.
    let reflection = reflect(-surface.V, normal);
    let rim = pow(1.0 - saturate(dot(normal, surface.V)), 3.0);
    let sky = smoothstep(-0.14, 0.38, reflection.y);
    // A soft skylight opens the shadow side at dawn. Use a distant
    // emitter so its angular extent stays constant as the player zooms.
    var input = lighting(m, vec3<f32>(0.0), vec3<f32>(0.0, 0.0, 1.0), view_normal, 0.04);
    input.layers[0].perceptual_roughness = max(m.rough, 0.32);
    let fill = panel(input, vec3<f32>(-3.9, 6.1, 3.2), vec2<f32>(8.0, 5.0), 585.0 * vec3<f32>(0.80, 0.90, 1.0));
    let light = panel(input, vec3<f32>(4.2, 4.6, 1.1), vec2<f32>(4.0, 3.0), 218.0 * vec3<f32>(1.0, 0.83, 0.66));
    var sheen = m.emission + fill + light;
    if coating == 3u {
        let horizon = exp(-45.0 * (reflection.y - 0.13) * (reflection.y - 0.13));
        sheen += vec3<f32>(0.065, 0.14, 0.22) * sky * (0.35 + rim)
            + vec3<f32>(0.19, 0.21, 0.23) * horizon;
    } else if coating != 4u {
        sheen += (0.024 * sky + 0.085 * rim) * (1.0 - m.rough) * vec3<f32>(0.64, 0.83, 1.0);
    }
    surface.material.base_color = vec4<f32>(m.color, 1.0);
    surface.material.metallic = m.metal;
    surface.material.perceptual_roughness = m.rough;
    surface.material.emissive = vec4<f32>(sheen, 0.0);
    let lit = apply_pbr_lighting(surface);
    let contrast = 0.21 * pow(max(lit.rgb / 0.21, vec3<f32>(0.0)), vec3<f32>(1.14));
    // Roll off the highlights before bloom so sunlit recognition stripes
    // remain legible against lighter paintwork.
    let peak = max(max(contrast.r, contrast.g), contrast.b);
    let graded = contrast / (1.0 + 0.30 * max(peak - 0.55, 0.0));
    out.color = main_pass_post_lighting_processing(surface, vec4<f32>(graded, 1.0));
    return out;
}
