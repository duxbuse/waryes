//! Short wheel and tread impressions for the grass vertex pass.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

// The first half of the texture stores one capsule per occupied cell,
// the second half holds overflow links. Entries keep their actual map
// position, so wrapping the grid cannot duplicate a track across the map.
const SIDE: usize = 64;
const CELLS: usize = SIDE * SIDE;
const CELL: f32 = 8.;

pub(super) fn mask() -> Image {
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: 2 * SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; 2 * CELLS * 16],
        TextureFormat::Rgba32Uint,
        RenderAssetUsages::all(),
    )
}

#[derive(Resource, Default)]
pub(crate) struct Tracks {
    pub(super) image: Handle<Image>,
    current: Vec<[u32; 4]>,
    previous: Vec<[u32; 4]>,
}

fn cell(p: IVec2) -> usize {
    (p.x as usize & (SIDE - 1)) + SIDE * (p.y as usize & (SIDE - 1))
}

impl Tracks {
    /// Swept contact of one tyre or tread, in playable metres.
    pub(crate) fn press(&mut self, a: Vec2, b: Vec2, radius: f32, pressure: f32) {
        let strength = (pressure.clamp(0., 1.) * 255.).round() as u32;
        if strength == 0 || self.current.len() >= CELLS {
            return;
        }
        let centre = a.midpoint(b);
        // WGSL unpack2x16snorm restores the half-segment to about a
        // millimetre. Reserve one byte each for radius and pressure.
        let half = (b - a) * 0.5;
        let component = |d: f32| ((d.clamp(-32., 32.) * (32767. / 32.)).round() as i16) as u16;
        let axis = u32::from(component(half.x)) | (u32::from(component(half.y)) << 16);
        let width = (radius * 32.).round().clamp(1., 255.) as u32;
        self.current.push([
            centre.x.to_bits(),
            centre.y.to_bits(),
            axis,
            (strength << 24) | (width << 16),
        ]);
    }

    // Both sighting buffers contain the same paths when paused, but can
    // visit them in different orders. Keep the strongest impressions at
    // the head of each cell for the shader's bounded search.
    fn prioritize(&mut self) {
        self.current
            .sort_unstable_by_key(|&[x, y, axis, flags]| (flags, x, y, axis));
    }

    fn encode(&self) -> Image {
        let mut image = mask();
        let pixels = image.data.as_mut().unwrap().as_chunks_mut::<16>().0;
        let mut next = CELLS;
        for &[x, z, axis, flags] in &self.current {
            let centre = vec2(f32::from_bits(x), f32::from_bits(z));
            let half = vec2(axis as i16 as f32, (axis >> 16) as i16 as f32) * (32. / 32767.);
            let reach = half.abs() + ((flags >> 16) & 255) as f32 / 32.;
            let lo = ((centre - reach) / CELL).floor().as_ivec2();
            let hi = ((centre + reach) / CELL).floor().as_ivec2();
            for j in lo.y..=hi.y {
                for i in lo.x..=hi.x {
                    let index = cell(ivec2(i, j));
                    let mut entry = flags;
                    if pixels[index][15] != 0 && next < pixels.len() {
                        pixels[next] = pixels[index];
                        entry |= next as u32;
                        next += 1;
                    }
                    for (channel, value) in pixels[index]
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip([x, z, axis, entry])
                    {
                        *channel = value.to_le_bytes();
                    }
                }
            }
        }
        image
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Tracks>()
        .add_systems(Update, upload.after(crate::field::animate));
}

fn upload(mut tracks: ResMut<Tracks>, mut images: ResMut<Assets<Image>>) {
    let tracks = &mut *tracks;
    // A parked convoy or paused game needs no uploads.
    tracks.prioritize();
    if tracks.current != tracks.previous {
        *images.get_mut(&tracks.image).unwrap() = tracks.encode();
    }
    std::mem::swap(&mut tracks.previous, &mut tracks.current);
    tracks.current.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Tracks {
        pub(crate) fn pressure_at(&mut self, p: Vec2) -> f32 {
            self.prioritize();
            pressure(&self.encode(), p)
        }
    }

    // Read the same packed capsules and chain indices as wind.wesl.
    fn pressure(image: &Image, p: Vec2) -> f32 {
        let pixels = image.data.as_ref().unwrap().as_chunks::<16>().0;
        let mut index = cell((p / CELL).floor().as_ivec2());
        let mut pressure = 0_f32;
        for _ in 0..12 {
            let [x, z, axis, flags] =
                std::array::from_fn(|i| u32::from_le_bytes(pixels[index].as_chunks::<4>().0[i]));
            let centre = vec2(f32::from_bits(x), f32::from_bits(z));
            let half = vec2(axis as i16 as f32, (axis >> 16) as i16 as f32) * (32. / 32767.);
            let delta = p - centre;
            let nearest = half * (delta.dot(half) / half.length_squared().max(1e-8)).clamp(-1., 1.);
            let radius = ((flags >> 16) & 255) as f32 / 32.;
            if radius > 0. {
                let fraction = delta.distance_squared(nearest) / radius.powi(2);
                let edge = 1. - blend((fraction - 0.26) / 0.74);
                pressure = pressure.max(edge * (flags >> 24) as f32 / 255.);
            }
            index = (flags & 65535) as usize;
            if index == 0 {
                break;
            }
        }
        pressure
    }

    #[test]
    fn both_tyre_paths_cross_a_grass_cell_edge_without_crushing_the_median() {
        let mut tracks = Tracks::default();
        for z in [1.5, 5.5] {
            tracks.press(vec2(-2., z), vec2(3., z), 0.55, 1.);
        }
        let image = tracks.encode();
        for x in [-1., 1.] {
            assert!(pressure(&image, vec2(x, 1.5)) > 0.95);
            assert!(pressure(&image, vec2(x, 5.5)) > 0.95);
            assert_eq!(pressure(&image, vec2(x, 3.5)), 0.);
        }
        assert_eq!(pressure(&image, vec2(5., 1.5)), 0.);
        assert_eq!(pressure(&image, vec2(1. + SIDE as f32 * CELL, 1.5)), 0.);
    }

    #[test]
    fn the_first_empty_frame_clears_the_uploaded_grass_mask() {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        let image = images.add(mask());
        let mut tracks = Tracks {
            image: image.clone(),
            ..default()
        };
        tracks.press(Vec2::ZERO, Vec2::X, 0.5, 1.);
        world.insert_resource(images);
        world.insert_resource(tracks);
        let mut schedule = Schedule::default();
        schedule.add_systems(upload);
        let sample = |world: &World| {
            pressure(
                world.resource::<Assets<Image>>().get(&image).unwrap(),
                Vec2::ZERO,
            )
        };
        schedule.run(&mut world);
        assert_eq!(sample(&world), 1.);
        schedule.run(&mut world);
        assert_eq!(sample(&world), 0.);
    }
}
