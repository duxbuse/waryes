//! The Armoury has a fixed set of poses. Bake their silhouettes in three
//! dimensions once, so the GPU can trace soft shadows from any direction
//! while a model turns. Each display has its own geometry and volume.
use super::*;
use bevy::{
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

// A slice contains four rows of four models. Keep four levels of padding
// around the occupied region for filtered lookups in finish.wesl.
const ACROSS: usize = 4;
const SIDE: usize = 80;
const LEVELS: usize = 5;

#[derive(Default)]
pub(super) struct Atlas {
    tiles: Vec<Vec<u8>>,
}

impl Atlas {
    pub fn insert(&mut self, mesh: &Mesh) -> usize {
        let index = self.tiles.len();
        self.tiles.push(voxelize(mesh));
        index
    }

    pub fn image(mut self) -> Image {
        let depth = self.tiles.len().div_ceil(ACROSS * ACROSS);
        let mut image = Image::new_uninit(
            Extent3d {
                width: (ACROSS * SIDE) as u32,
                height: (ACROSS * SIDE) as u32,
                depth_or_array_layers: (depth * SIDE) as u32,
            },
            TextureDimension::D3,
            TextureFormat::R8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        let mut pixels = Vec::new();
        for level in 0..LEVELS {
            let n = SIDE >> level;
            let width = n * ACROSS;
            let base = pixels.len();
            pixels.resize(base + width * width * depth * n, 0);
            for (index, tile) in self.tiles.iter_mut().enumerate() {
                let ox = (index % ACROSS) * n;
                let oy = (index / ACROSS % ACROSS) * n;
                let oz = (index / (ACROSS * ACROSS)) * n;
                for (i, row) in tile.chunks_exact(n).enumerate() {
                    let start = base + ((oz + i / n) * width + oy + i % n) * width + ox;
                    pixels[start..start + n].copy_from_slice(row);
                }
                if level + 1 < LEVELS {
                    reduce(tile, n);
                }
            }
        }
        image.data = Some(pixels);
        image.texture_descriptor.mip_level_count = LEVELS as u32;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Linear,
            ..default()
        });
        image
    }
}

fn voxelize(mesh: &Mesh) -> Vec<u8> {
    let mut cells = vec![0; SIDE.pow(3)];
    let points: Vec<_> = positions(mesh).map(|p| (p + 0.5) * SIDE as f32).collect();
    let mut indices = mesh.indices().expect("indexed display mesh").iter();
    while let Some(a) = indices.next() {
        let a = points[a];
        let b = points[indices.next().unwrap()];
        let c = points[indices.next().unwrap()];
        let extent = a.max(b).max(c) - a.min(b).min(c);
        let steps = (extent.max_element() * 1.5).ceil().max(1.) as usize;
        let u = (b - a) / steps as f32;
        let v = (c - a) / steps as f32;
        for i in 0..=steps {
            let row = a + u * i as f32;
            for j in 0..=steps - i {
                let [x, y, z] = (row + v * j as f32).as_uvec3().to_array();
                cells[(z as usize * SIDE + y as usize) * SIDE + x as usize] = 255;
            }
        }
    }
    cells
}

// Reduce within one tile. A sheet covers four of the eight child voxels,
// so preserve its projected area as the shadow cone grows.
fn reduce(tile: &mut Vec<u8>, n: usize) {
    let side = n / 2;
    for z in 0..side {
        for y in 0..side {
            for x in 0..side {
                let cell = (z * n + y) * n + x;
                let mut sum = 0_u16;
                for offset in [0, n, n * n, n * n + n] {
                    let i = cell * 2 + offset;
                    sum += u16::from(tile[i]) + u16::from(tile[i + 1]);
                }
                tile[(z * side + y) * side + x] = ((sum + 2) / 4).min(255) as u8;
            }
        }
    }
    tile.truncate(side.pow(3));
}

#[test]
fn shelf_and_roof_stay_separate_through_the_shadow_bake() {
    let mut mesh = Mesh::from(Cuboid::new(0.6, 0.08, 0.6));
    let mut roof = mesh.clone();
    roof.transform_by(Transform::from_xyz(0., 0.3, 0.));
    mesh.merge(&roof).unwrap();
    let mut cells = voxelize(&mesh);
    for n in [SIDE, SIDE / 2] {
        let occupied = |y: f32| {
            let row = ((y + 0.5) * n as f32) as usize;
            cells[(n / 2 * n + row) * n + n / 2] > 0
        };
        assert!(occupied(0.04));
        assert!(!occupied(0.15));
        assert!(occupied(0.26));
        reduce(&mut cells, n);
    }
}
