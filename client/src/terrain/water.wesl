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
    let current = v.uv_b * smoothstep(0.0, 60.0, bank);
    let wind = vec2<f32>(0.54, 0.84);
    let reach = p + 58.0 * bend(p / 310.0);
    let wave_pos = reach + 9.0 * bend(reach / 53.0);
    let swell = sample_wave((wave_pos - wind * t * 2.1) / 786.0);
    let ripples = drift((wave_pos + swell.xy * 3.0 - wind * t * 0.82) / 149.0, current / 149.0, t);
    let turn = mat2x2<f32>(vec2<f32>(0.8, -0.6), vec2<f32>(0.6, 0.8));
    let chop = sample_wave(turn * (wave_pos - vec2<f32>(-0.24, 0.61) * t + ripples.xy) / 47.0);
    let slope = 0.40 * swell.xy + 0.85 * ripples.xy + 0.48 * (chop.xy * turn);
    surface.N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    let shallows = 1.0 - smoothstep(0.0, 93.0, depth);
    let colour = surface.material.base_color.rgb * vec3<f32>(0.80, 0.98, 1.04);
    let water = colour * (0.92 + swell.z * 0.31 + ripples.z * 0.30)
        + vec3<f32>(0.01, 0.084, 0.070) * shallows;

    // Thin broken wash moves in towards the actual bank and the lips of
    // causeways. Fade it out before it becomes a flickering line at map zoom.
    let pixel = length(dpdx(p));
    let edge = bank + ripples.z * 2.4 + chop.w * 1.6;
    let wash = sin(1.4 * edge + 2.0 * t + 4.0 * ripples.w + 2.0 * swell.w);
    let foam = (1.0 - smoothstep(0.0, 7.0, edge)) *
        smoothstep(0.07, 0.66, wash * 0.32 + ripples.w + chop.w * 0.65 + 0.25)
        * (1.0 - smoothstep(0.6, 3.0, pixel));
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
        surface.material.emissive = vec4<f32>(glow * fresnel * (1.0 - foam), 0.0);

        // Orthographic rays are parallel. Broaden the low sun's reflection
        // onto the shallow wave slopes and let the shadow pass mask the glints.
        let half_dir = normalize(sun + surface.V);
        let tilt = half_dir.xz * (0.17 / max(0.17, length(half_dir.xz)));
        let crest = normalize(vec3<f32>(tilt.x, 1.0, tilt.y));
        let glint = pow(saturate(dot(crest, surface.N)), 620.0);
        let gust = smoothstep(-0.25, 0.32, swell.w + 0.2 * swell.z);
        let detail = 1.0 - smoothstep(1.5, 8.0, pixel);
        water_light += vec3<f32>(glint * gust * detail * facing * (1.0 - sun.y) * 1.9);
    }
    surface.material.base_color = vec4<f32>(mix(water_light, vec3<f32>(0.47, 0.69, 0.74), foam), 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
