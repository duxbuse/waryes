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
    }

    // Thin broken wash moves in towards the actual bank and the lips of
    // causeways. Fade it out before it becomes a flickering line at map zoom.
    let edge = bank + ripples.z * 1.75 + chop.w + capillary.z * 0.6;
    let wash = sin(1.7 * edge + 2.0 * t + 4.0 * ripples.w + 2.0 * swell.w);
    var foam = (1.0 - smoothstep(1.0, 6.5, edge)) *
        smoothstep(0.06, 0.67, wash * 0.32 + ripples.w + chop.w * 0.62 + capillary.w * 0.8 + 0.13)
        * (1.0 - smoothstep(0.45, 2.4, pixel));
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
        surface.material.emissive = vec4<f32>(glow * fresnel * (1.0 - foam) * (1.0 - 0.72 * mirror) + reflected, 0.0);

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
        water_light += vec3<f32>(glint * breeze * detail * facing * (1.0 - sun.y) * 1.4 * glitter);
    }
    surface.material.base_color = vec4<f32>(mix(water_light, vec3<f32>(0.47, 0.69, 0.74), foam), 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
