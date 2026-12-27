import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    mesh_view_bindings::lights,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var wave_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> metres: f32;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var shingle: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> board: u32;

fn sample_wave(p: vec2<f32>) -> vec4<f32> {
    return textureSample(waves, wave_sampler, p) - vec4<f32>(0.5);
}

// Bend wave fronts over long reaches and again over short stretches.
// The bends stay fixed in world space while the water moves through them.
// No floor or fract here: the sampler needs continuous mip gradients.
fn bend(p: vec2<f32>) -> vec2<f32> {
    let a = vec2<f32>(dot(p, vec2<f32>(0.93, 0.37)), dot(p, vec2<f32>(-0.51, 0.79)));
    let b = vec2<f32>(dot(p, vec2<f32>(-0.32, 1.24)), dot(p, vec2<f32>(1.17, 0.69)));
    return sin(a + 0.7 * sin(b));
}

// Reset each sample while the other one is visible. Limiting the lifetime
// of each patch prevents stretching where the water slows on a bend.
fn drift(p: vec2<f32>, velocity: vec2<f32>, t: f32) -> vec4<f32> {
    let a = fract(t / 10.0);
    let b = fract(a + 0.5);
    let w = smoothstep(0.0, 1.0, abs(2.0 * a - 1.0));
    let first = sample_wave(p - (a - 0.5) * 10.0 * velocity);
    let second = sample_wave(p - (b - 0.5) * 10.0 * velocity);
    // Blending two independent wave slopes reduces their variance. Restore
    // it where the current separates the samples.
    let gain = inverseSqrt((1.0 - w) * (1.0 - w) + w * w);
    return mix(first, second, w) * mix(1.0, gain, smoothstep(0.0, 0.008, length(velocity)));
}

@fragment
fn fragment(v: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(v, front);
    let t = bitcast<f32>(get_tag(v.instance_index));
    let p = v.world_position.xz * metres;
    let bank = max(v.uv.x, 0.0);
    let depth = max(v.uv.y, 0.0);
    let reservoir = v.color.a <= 0.0;
    // One is a municipal basin, two a natural shore. Intake reflections
    // replace this channel near the pumps, where river staining is zero.
    let natural = saturate(v.color.a - 1.0);
    let current = select(v.uv_b, vec2<f32>(0.0), reservoir) * smoothstep(0.0, 60.0, bank);
    let wind = vec2<f32>(0.54, 0.84);
    let reach = p + 58.0 * bend(p / 310.0);
    let wave_pos = reach + 9.0 * bend(reach / 53.0);
    let swell = sample_wave((wave_pos - wind * t * 2.1) / 786.0);
    let ripples = drift((wave_pos + swell.xy * 3.0 - wind * t * 0.82) / 149.0, current / 149.0, t);
    let turn = mat2x2<f32>(vec2<f32>(0.8, -0.6), vec2<f32>(0.6, 0.8));
    let chop = sample_wave(turn * (wave_pos - vec2<f32>(-0.24, 0.61) * t + ripples.xy) / 47.0);
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    // The first ruffles come and go in streaks, before a whole swell
    // passes. The two wave trains cross at different bearings.
    let breeze = smoothstep(-0.22, 0.28, swell.w + 0.33 * ripples.w);
    let gusts = sample_wave((turn * reach - wind * t * 2.6) / 394.0);
    let ruffle = smoothstep(-0.11, 0.21, 0.9 * gusts.w + 0.72 * swell.w + 0.37 * ripples.w);
    let capillary = sample_wave(((wave_pos + ripples.xy * 0.5) * turn - wind * t * 0.44) / 16.0);
    let slope = 0.19 * swell.xy + 0.38 * ripples.xy
        + (0.45 + breeze * 0.55) * (0.55 * (chop.xy * turn) + 0.52 * (turn * capillary.xy));
    surface.N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // Vary the depth of the shelf over long reaches. Only the refracted
    // view moves. Neither the beds of weed nor the shingle drift downstream.
    let colour = surface.material.base_color.rgb * vec3<f32>(0.42, 0.68, 0.61);
    var water = colour * (0.90 + swell.z * 0.11 + ripples.z * 0.13);
    let dx = dpdx(p);
    let dy = dpdy(p);
    if depth < 145.0 {
        let bed = p - slope * (0.8 + min(depth, 30.0) * 0.025);
        let shelf = textureSampleGrad(shingle, wave_sampler, turn * bed / 243.0, turn * dx / 243.0, turn * dy / 243.0) - 0.5;
        let stone = textureSampleGrad(shingle, wave_sampler, bed / 38.0, dx / 38.0, dy / 38.0) - 0.5;
        let mottle = shelf.a + 0.48 * stone.a + 0.24 * shelf.b;
        let shoal = 1.0 - smoothstep(0.0, 76.0 + 74.0 * mottle, depth);
        let gravel = smoothstep(-0.12, 0.19, mottle + 0.27 * stone.b);
        let light = max(0.15, 1.0 + 0.48 * stone.b + 0.50 * shelf.b + 0.24 * stone.g);
        let bottom = mix(vec3<f32>(0.009, 0.038, 0.035), vec3<f32>(0.24, 0.25, 0.14), gravel);
        let transmission = exp(-depth * vec3<f32>(0.096, 0.057, 0.062));
        let green = vec3<f32>(0.005, 0.097, 0.059) * (0.65 + 0.99 * mottle);
        water = mix(water + green * shoal, bottom * light, transmission * shoal);
        let silt = natural * shoal * smoothstep(-0.3, 0.19, mottle);
        if board == 2u {
            // Iron oxides in the settled shallows below the two slag tips.
            let ore = mix(vec3<f32>(0.078, 0.052, 0.044), vec3<f32>(0.24, 0.113, 0.041), gravel);
            water = mix(water, ore * light, 0.79 * silt);
        } else if board == 1u {
            let salt = smoothstep(7000.0, 9300.0, p.y) * smoothstep(-4800.0, 4100.0, p.x);
            let deposit = mix(vec3<f32>(0.044, 0.036, 0.033), vec3<f32>(0.21, 0.26, 0.22), salt);
            water = mix(water, deposit * light, 0.57 * silt);
        } else if board == 0u || board == 4u {
            // Darker weedy bars in the south. Pale shingle in upland water.
            let southern = select(0.0, smoothstep(-1300.0, 5100.0, p.y), board == 0u);
            let shelf_colour = mix(vec3<f32>(0.13, 0.16, 0.13), vec3<f32>(0.048, 0.078, 0.024), southern);
            water = mix(water, shelf_colour * light, 0.52 * silt);
        }
    }

    // Wash follows the bank beneath the bridge. Fade it out before it
    // becomes a flickering line at map zoom.
    let edge = bank + ripples.z * 1.75 + chop.w + capillary.z * 0.6;
    let wash = sin(1.7 * edge + 2.0 * t + 4.0 * ripples.w + 2.0 * swell.w);
    var foam = (1.0 - smoothstep(1.0, 6.5, edge)) *
        smoothstep(0.06, 0.67, wash * 0.32 + ripples.w + chop.w * 0.62 + capillary.w * 0.8 + 0.13)
        * (1.0 - smoothstep(0.45, 2.4, pixel));
    if board == 0u {
        // The split current skirts Lockfast. A weaker back eddy catches the
        // wash in South Bastion's lee. Stretch the same gust field into
        // streaks that follow the shore rather than drawing concentric rings.
        let eddy = p - vec2<f32>(435.0, 8820.0);
        let spin = 1.0 - smoothstep(11.0, 463.0, length(eddy));
        let angle = spin * 3.5;
        let twist = mat2x2<f32>(vec2<f32>(cos(angle), sin(angle)), vec2<f32>(-sin(angle), cos(angle)));
        let q = twist * eddy;
        let head = 1.0 - smoothstep(280.0, 1430.0, length(p + vec2<f32>(735.0, 8640.0)));
        let trace = mix(depth + 15.0 * swell.w, q.x + 7.0 * ripples.w, spin);
        let uv = vec2<f32>(trace / 720.0, (p.y - 4.0 * t) / 6100.0);
        let streak = textureSampleGrad(waves, wave_sampler, uv, dx / 720.0, dy / 720.0).b;
        let fan = head * (1.0 - smoothstep(45.0, 347.0, depth));
        water += vec3<f32>(0.035, 0.077, 0.074) * natural * max(fan, spin) * smoothstep(0.49, 0.86, streak);
    }
    var ice = 0.0;
    if board == 3u {
        // The tide fans out beyond the narrows. Carry broad changes of
        // colour along the streamlines, with wisps on their outer edges.
        // A continuous density field avoids the repeated bright dashes
        // that thresholding a stretched wave crest produces at map zoom.
        let mouth = natural * smoothstep(2500.0, 7000.0, p.y);
        let head = natural * (1.0 - smoothstep(-3600.0, -1200.0, p.y));
        let lead = smoothstep(170.0, 780.0, depth);
        let tide = p + 272.0 * bend(p / 1240.0) + 39.0 * bend(p / 281.0);
        let stream = vec2<f32>((tide.x + 0.16 * tide.y) / (1.0 + 0.72 * mouth),
            tide.y - 0.26 * tide.x - 0.37 * t);
        let wide = vec2<f32>(1.0 / 4110.0, 1.0 / 18700.0);
        let swath = textureSampleGrad(shingle, wave_sampler, stream * wide, dx * wide, dy * wide).a - 0.5;
        let shear = vec2<f32>(stream.x + 243.0 * swath, stream.y - 0.29 * t);
        let fine = vec2<f32>(1.0 / 1310.0, 1.0 / 23500.0);
        let threads = textureSampleGrad(waves, wave_sampler, shear * fine, dx * fine, dy * fine) - 0.5;
        let density = 0.82 * swath + 0.23 * threads.a + 0.12 * threads.b;
        let slush = smoothstep(-0.13, 0.41, density) * (0.24 + 0.76 * mouth) * natural;
        water *= mix(vec3<f32>(0.49, 0.54, 0.70), vec3<f32>(0.43, 0.61, 0.81), lead);
        water *= 1.0 + natural * (0.53 + 0.22 * mouth) * density;
        water += vec3<f32>(0.012, 0.032, 0.035) * slush * (1.0 - 0.45 * lead);

        // Stationary blue ice welds together in sheltered reaches. The
        // outer shelf breaks into rafts, then small chips near the mouth.
        // Sample fractures at different scales and orientations so floes
        // vary in size and the near-shore ice has fewer dark dividing lines.
        let pack = p + 113.0 * bend(p / 398.0) + 18.0 * bend(p / 93.0);
        let mass = textureSampleGrad(shingle, wave_sampler, turn * pack / 4230.0,
            turn * dx / 4230.0, turn * dy / 4230.0);
        let plates = textureSampleGrad(shingle, wave_sampler, pack / 1830.0,
            dx / 1830.0, dy / 1830.0);
        let brash = textureSampleGrad(shingle, wave_sampler, turn * pack / 628.0,
            turn * dx / 628.0, turn * dy / 628.0);
        let range = mix(37.0, 192.0 + 250.0 * head + 80.0 * mouth, natural);
        let thickness = 0.16 + 1.12 * mass.a + 0.39 * plates.a + 0.14 * brash.a - depth / range;
        let shelter = smoothstep(-0.16, 0.98, thickness);
        let margin = 1.0 - smoothstep(0.0, 43.0, depth - bank);
        let pieces = mix(mass.b, plates.b, 0.56 + 0.4 * mouth);
        let fracture = mix(pieces, brash.b, 0.11 + 0.28 * mouth + 0.18 * (1.0 - shelter));
        let floe = smoothstep(0.29, 0.58, fracture + (shelter - 0.61) * 0.58);
        ice = floe * smoothstep(0.04, 0.49, shelter) * margin;
        if reservoir {
            let intake = length(vec2<f32>(abs(v.uv_b.x) + v.color.a, v.uv_b.y));
            ice *= smoothstep(21.0, 44.0, intake);
            water *= 0.65 + 0.35 * smoothstep(0.0, 37.0, intake);
        }
        let snow = smoothstep(0.26, 0.85, 0.52 * fracture + 0.31 * plates.a + 0.17 * brash.a);
        let frost = mix(vec3<f32>(0.047, 0.105, 0.149), vec3<f32>(0.28, 0.43, 0.51), snow);
        water = mix(water, frost * (0.73 + 0.44 * mass.a), ice);
        // Reduce unresolved wave glints in the cold water, retaining the
        // fine movement of the open surface around pumps and piers.
        let distant = smoothstep(0.46, 3.1, pixel);
        let flat = mix(0.19 * distant + 0.14 * slush, 0.94, ice);
        surface.N = normalize(mix(surface.N, vec3<f32>(0.0, 1.0, 0.0), flat));
        surface.material.perceptual_roughness += ice * 0.32 + 0.06 * distant;
        let spray = natural * (1.0 - smoothstep(5.0, 27.0, bank)) * mouth;
        foam = max(foam, spray * smoothstep(0.28, 0.79, brash.a + 0.25 * ripples.w) * 0.26) * (1.0 - ice);
    }
    // The intake plinth displaces the water. Break the reflected shaft and
    // window light up on individual facets, fading them at tactical zoom.
    var reflected = vec3<f32>(0.0);
    var mirror = 0.0;
    if reservoir && pixel < 2.0 {
        let q = v.uv_b + vec2<f32>(select(-v.color.a, v.color.a, v.uv_b.x >= 0.0), 0.0);
        let rim = max(0.0, length(q) - 6.2);
        let detail = 1.0 - smoothstep(0.45, 2.0, pixel);
        let ring = rim + chop.z * 0.55 + capillary.z * 0.44 + ripples.z * 0.39;
        let crest = sin(3.9 * ring - 2.6 * t + ripples.w * 1.7);
        let wake = (1.0 - smoothstep(0.0, 3.6, rim)) * detail;
        water *= 1.0 - wake * (0.36 + 0.16 * crest);
        let exposed = smoothstep(-0.66, 0.22, -dot(q, wind) / 7.0 + ripples.w + chop.w);
        foam += wake * exposed * smoothstep(0.24, 0.84, 0.37 * crest + capillary.w + 0.12);
        let view = normalize(surface.V.xz);
        let dist = q - slope * (5.0 + 0.49 * min(rim, 24.0));
        let across = dot(dist, vec2<f32>(view.y, -view.x));
        let along = dot(dist, view);
        let column = length(vec2<f32>(across, along - clamp(along, 0.0, 14.0)));
        mirror = (1.0 - smoothstep(4.0, 7.1, column)) * detail;
        water *= 1.0 - 0.47 * mirror;
        let glass = smoothstep(16.5, 18.0, along) * (1.0 - smoothstep(18.0, 19.5, along));
        reflected = vec3<f32>(0.24, 0.091, 0.028) * glass * mirror *
            smoothstep(0.06, 0.84, cos(across * 1.93));
    }
    var water_light = water;
    // Reflect the sky on the moving wave normals. A low sun warms the
    // horizon while upward-facing facets still pick up the cool zenith.
    if lights.n_directional_lights > 0u {
        let sun = lights.directional_lights[0].direction_to_light;
        let radiance = lights.directional_lights[0].color.rgb;
        let tint = radiance / max(0.001, max(radiance.r, max(radiance.g, radiance.b)));
        let ray = reflect(-surface.V, surface.N);
        let facing = saturate(dot(ray, sun));
        let horizon = 1.0 - saturate(ray.y);
        let warmth = (1.0 - sun.y) * smoothstep(0.1, 0.95, facing);
        let sky = mix(vec3<f32>(0.09, 0.24, 0.48), vec3<f32>(0.65, 0.80, 1.0), horizon);
        let glow = mix(sky, tint * 1.8, warmth);
        let fresnel = 0.025 + 0.36 * pow(1.0 - saturate(dot(surface.N, surface.V)), 3.0);
        surface.material.emissive = vec4<f32>(glow * fresnel * (1.0 - foam) * (1.0 - 0.72 * mirror) * (1.0 - ice) + reflected, 0.0);

        // Orthographic rays are parallel. Broaden the low sun's reflection
        // onto the shallow wave slopes and let the shadow pass mask the glints.
        let half_dir = normalize(sun + surface.V);
        // When the sun aligns with the parallel view rays the entire lake
        // can flash silver. Let the wind open darker lanes in this reflection.
        let aligned = 1.0 - smoothstep(0.04, 0.28, length(half_dir.xz));
        // At several metres per pixel the facets of a gust blur together.
        // Preserve broad lanes in the sun path without hard specular islands.
        let footprint = smoothstep(0.65, 5.0, pixel);
        let lanes = mix(ruffle, 0.47 + 0.24 * swell.w, footprint);
        surface.material.reflectance *= 1.0 - aligned * (0.76 - 0.55 * lanes);
        surface.material.perceptual_roughness += aligned * (0.14 - 0.11 * lanes);
        let tilt = half_dir.xz * (0.17 / max(0.17, length(half_dir.xz)));
        let crest = normalize(vec3<f32>(tilt.x, 1.0, tilt.y));
        let glint = pow(saturate(dot(crest, surface.N)), 460.0);
        let detail = 1.0 - smoothstep(0.5, 5.0, pixel);
        let glitter = mix(0.65 + 0.68 * ruffle, 0.12 + 0.79 * ruffle, aligned);
        water_light += vec3<f32>(glint * breeze * detail * (1.0 - ice) * facing * (1.0 - sun.y) * 1.4 * glitter);
    }
    surface.material.base_color = vec4<f32>(mix(water_light, vec3<f32>(0.47, 0.69, 0.74), foam), 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
