//! Small repeating albedo tiles for the rock, grass and waves. Only colour
//! varies. None of this changes the authored map or the simulation.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Clone, Default)]
pub(super) struct Grain {
    pub ground: Handle<Image>,
    pub sea: Handle<Image>,
    pub fields: Handle<Image>,
    pub woodland: Handle<Image>,
}
impl Grain {
    pub fn load(images: &mut Assets<Image>) -> Self {
        Self {
            ground: images.add(material(false)),
            sea: images.add(material(true)),
            fields: images.add(meadows::texture()),
            woodland: images.add(woods::texture()),
        }
    }
}

fn grain(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(0x6c8e9cf5) ^ y.wrapping_mul(0xa185cbd3);
    h = (h ^ (h >> 15)).wrapping_mul(0x7feb352d);
    (h ^ (h >> 16)) as f32 / (u32::MAX as f32) - 0.5
}
/// Periodic value noise. Lattice frequencies are powers of two.
pub(super) fn pigment(p: Vec2, nu: u32, nv: u32) -> f32 {
    let t = p * vec2(nu as f32, nv as f32);
    let [i, j] = t.floor().as_ivec2().to_array().map(|v| v as u32);
    let [u, v] = (t - t.floor()).to_array().map(blend);
    let sample = |x, y| grain(x & (nu - 1), y & (nv - 1));
    let row = |y| sample(i, y) * (1. - u) + sample(i.wrapping_add(1), y) * u;
    row(j) * (1. - v) + row(j.wrapping_add(1)) * v
}
fn material(sea: bool) -> Image {
    const N: usize = 1024;
    tile::<N>(|p| {
        let wind = pigment(p, 8, 8);
        let [x, y] = (p * N as f32).as_uvec2().to_array();
        let grit = grain(x, y);
        if sea {
            let q = p + vec2(0., wind * 0.024 + pigment(p, 32, 16) * 0.006);
            let ripple = pigment(q, 32, 512);
            0.72 + wind * 0.34
                + 0.24 * pigment(q, 16, 64)
                + 0.33 * ripple
                + if ripple > 0.35 { 0.21 } else { 0. }
        } else {
            let q = p + vec2(wind, pigment(p + 0.5, 16, 16)) * 0.042;
            let drift = pigment(q, 32, 16);
            0.76 + 0.34 * wind
                + 0.29 * drift
                + 0.27 * pigment(q, 64, 128)
                + 0.22 * pigment(q, 256, 256)
                + grit * 0.25
        }
    })
}

/// Bake a periodic greyscale albedo in linear space and filter the entire
/// mip chain so subpixel features stay stable at tactical and overview zoom.
pub(super) fn tile<const N: usize>(mut albedo: impl FnMut(Vec2) -> f32) -> Image {
    assert!(N.is_power_of_two());
    let mut data = Vec::with_capacity(N * N * 6);
    for y in 0..N {
        for x in 0..N {
            let p = vec2(x as f32, y as f32) / N as f32;
            let a = albedo(p);
            let level = (a * 255.).clamp(20., 255.) as u8;
            data.extend([level, level, level, 255]);
        }
    }
    let mut start = 0;
    let mut n = N;
    while n > 1 {
        for j in (0..n).step_by(2) {
            for i in (0..n).step_by(2) {
                let k = start + 4 * (j * n + i);
                let avg = ([0, 4, n * 4, n * 4 + 4]
                    .map(|d| data[k + d] as u32)
                    .iter()
                    .sum::<u32>()
                    + 2)
                    / 4;
                data.extend([avg as u8, avg as u8, avg as u8, 255]);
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
    let image = material(false);
    let pixels: usize = (0..image.texture_descriptor.mip_level_count)
        .map(|k| (1024 >> k as usize) * (1024 >> k as usize))
        .sum();
    assert_eq!(image.data.unwrap().len(), pixels * 4);
}
