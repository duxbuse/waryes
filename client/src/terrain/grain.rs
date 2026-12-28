//! Small repeating terrain textures, baked once for all five maps.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Clone, Default)]
pub(super) struct Grain {
    pub ground: Handle<Image>,
    pub damage: Handle<Image>,
    pub trampling: Handle<Image>,
    pub turf: Handle<Image>,
    pub waves: Handle<Image>,
    pub shingle: Handle<Image>,
    pub fields: Handle<Image>,
    pub woodland: Handle<Image>,
    pub crowns: Handle<Image>,
}
impl Grain {
    pub fn load(images: &mut Assets<Image>) -> Self {
        Self {
            ground: images.add(ground()),
            damage: images.add(damage::mask(&[])),
            trampling: images.add(trampling::mask()),
            turf: images.add(turf()),
            waves: images.add(water::waves()),
            shingle: images.add(shingle()),
            fields: images.add(meadows::texture()),
            woodland: images.add(woods::texture()),
            crowns: images.add(woods::canopy_relief()),
        }
    }
}

// Rounded pieces of fractured bedrock. The nearest pair of cells
// determine how deep a fissure runs. Keep the smaller chips on the
// same surface so they weather the rock on both sides of the water.
fn relief(p: Vec2) -> f32 {
    let warp = vec2(pigment(p, 16, 16), pigment(p + 0.3, 16, 16));
    let q = p * 32. + warp * 0.55 + pigment(p, 128, 128) * 0.13;
    let cell = q.floor().as_ivec2();
    let (mut near, mut second, mut height) = (4., 4., 0.);
    for y in -1..=1 {
        for x in -1..=1 {
            let c = cell + ivec2(x, y);
            let [i, j] = (c & IVec2::splat(31)).as_uvec2().to_array();
            let centre = c.as_vec2() + 0.5 + vec2(grain(i, j), grain(i + 32, j)) * 0.9;
            let d = q.distance_squared(centre);
            if d < near {
                second = near;
                near = d;
                height = grain(i, j + 32);
            } else if d < second {
                second = d;
            }
        }
    }
    0.21 + (0.42 + height * 0.33) * blend((second - near) * 2.6)
        + 0.20 * pigment(p, 64, 64)
        + 0.16 * pigment(p, 256, 256)
}

// RG stores the slope, B the relief and A the slower changes between
// sand, weed and rock. Differentiate once, then filter all four together.
fn shingle() -> Image {
    const N: usize = 512;
    let heights: Vec<_> = (0..N * N)
        .map(|i| relief(vec2((i % N) as f32, (i / N) as f32) / N as f32))
        .collect();
    rgba::<N>(|p| {
        let [x, y] = (p * N as f32).as_uvec2().to_array().map(|v| v as usize);
        let h = |i: usize, j: usize| heights[(j % N) * N + i % N];
        let slope = vec2(h(x + 1, y) - h(x + N - 1, y), h(x, y + 1) - h(x, y + N - 1));
        let patch =
            0.5 + 0.65 * pigment(p, 8, 8) + 0.34 * pigment(p, 32, 32) + 0.21 * pigment(p, 128, 128);
        [0.5 + slope.x, 0.5 + slope.y, h(x, y), patch].map(|v| (v * 255.) as u8)
    })
}

fn grain(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x6c8e9cf5) ^ y.wrapping_mul(0xa185cbd3);
    h = (h ^ (h >> 15)).wrapping_mul(0x7feb352d);
    (h ^ (h >> 16)) as f32 / (u32::MAX as f32) - 0.5
}
/// Periodic value noise. Lattice frequencies are powers of two.
pub(crate) fn pigment(p: Vec2, nu: u32, nv: u32) -> f32 {
    let t = p * vec2(nu as f32, nv as f32);
    let [i, j] = t.floor().as_ivec2().to_array().map(|v| v as u32);
    let [u, v] = (t - t.floor()).to_array().map(blend);
    let sample = |x, y| grain(x & (nu - 1), y & (nv - 1));
    let row = |y| sample(i, y) * (1. - u) + sample(i.wrapping_add(1), y) * u;
    row(j) * (1. - v) + row(j.wrapping_add(1)) * v
}
fn ground() -> Image {
    const N: usize = 1024;
    tile::<N>(|p| {
        let wind = pigment(p, 8, 8);
        let [x, y] = (p * N as f32).as_uvec2().to_array();
        let grit = grain(x, y);
        let q = p + vec2(wind, pigment(p + 0.5, 16, 16)) * 0.042;
        let drift = pigment(q, 32, 16);
        0.76 + 0.34 * wind
            + 0.29 * drift
            + 0.27 * pigment(q, 64, 128)
            + 0.15 * pigment(q, 256, 256)
            + grit * 0.09
    })
}

// A close layer independent of the kilometre-scale ground and parcel UVs.
// Draw tapered strokes in little fans. Wrap every stroke before filtering
// so a tuft crossing the tile edge keeps both its root and its tips.
fn turf() -> Image {
    const N: usize = 1024;
    let mut blades = vec![0.; N * N];
    for i in 0..14_000 {
        let root = vec2(grain(i, 1), grain(i, 2)) * N as f32;
        let lean = grain(i, 3) * 1.6;
        let light = grain(i, 4);
        for j in 0..4 {
            let slope = lean + (j as f32 - 1.5) * 0.48;
            let height = 12. + 11. * grain(i, 5 + j);
            let value = light * 0.56 + grain(i, 9 + j) * 0.86;
            for k in 0..height as i32 {
                let t = k as f32 / height;
                let tone = value + (t - 0.4) * 0.64;
                let x = root.x + slope * k as f32;
                let y = (root.y as i32 - k) as usize & (N - 1);
                for dx in -1..=1 {
                    let col = x.round() as i32 + dx;
                    let coverage = (1.85 - 1.2 * t - (col as f32 - x).abs()).clamp(0., 1.);
                    let pixel = &mut blades[y * N + (col as usize & (N - 1))];
                    *pixel += (tone - *pixel) * coverage;
                }
            }
        }
    }
    rgba::<N>(|p| {
        let [x, y] = (p * N as f32).as_uvec2().to_array();
        let strokes = blades[y as usize * N + x as usize];
        let clumps = pigment(p, 128, 128);
        let dry = pigment(p, 16, 16);
        let grit = grain(x, y);
        [strokes, clumps, dry, grit].map(|v| ((0.5 + v) * 255.) as u8)
    })
}

/// Bake a periodic greyscale albedo in linear space and filter the entire
/// mip chain so subpixel features stay stable at tactical and overview zoom.
pub(crate) fn tile<const N: usize>(mut albedo: impl FnMut(Vec2) -> f32) -> Image {
    rgba::<N>(|p| {
        let level = (albedo(p) * 255.).clamp(20., 255.) as u8;
        [level, level, level, 255]
    })
}

pub(crate) fn rgba<const N: usize>(mut pixel: impl FnMut(Vec2) -> [u8; 4]) -> Image {
    assert!(N.is_power_of_two());
    let mut data = Vec::with_capacity(N * N * 6);
    for y in 0..N {
        for x in 0..N {
            let p = vec2(x as f32, y as f32) / N as f32;
            data.extend(pixel(p));
        }
    }
    let mut start = 0;
    let mut n = N;
    while n > 1 {
        for j in (0..n).step_by(2) {
            for i in (0..n).step_by(2) {
                let k = start + 4 * (j * n + i);
                for channel in 0..4 {
                    let sum = [0, 4, n * 4, n * 4 + 4]
                        .map(|d| data[k + d + channel] as u32)
                        .iter()
                        .sum::<u32>();
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        start += n * n * 4;
        n /= 2;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = N.ilog2() + 1;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[test]
fn material_wraps_and_has_every_mipmap() {
    let p = vec2(0.142, 0.98);
    assert!((pigment(p, 16, 32) - pigment(p + 1., 16, 32)).abs() < 0.00001);
    let image = ground();
    let pixels: usize = (0..image.texture_descriptor.mip_level_count)
        .map(|k| (1024 >> k as usize) * (1024 >> k as usize))
        .sum();
    assert_eq!(image.data.unwrap().len(), pixels * 4);
}

#[test]
fn soil_grain_stays_quieter_than_broad_changes_in_the_pasture() {
    let image = ground();
    let data = image.data.as_ref().unwrap();
    let difference = |step: usize| {
        let (mut sum, mut count) = (0u64, 0u64);
        for row in data.as_chunks::<{ 4 * 1024 }>().0.iter().take(1024) {
            for x in (0..1024 - step).step_by(4) {
                sum += u64::from(row[x * 4].abs_diff(row[(x + step) * 4]));
                count += 1;
            }
        }
        sum as f32 / count as f32
    };
    let (grain, wash) = (difference(1), difference(48));
    assert!(
        grain * 2.5 < wash,
        "single texel {grain}, broad spacing {wash}"
    );
}
