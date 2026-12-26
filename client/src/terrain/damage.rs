//! The persistent ground batches are too coarse for a shell hole. Clip the
//! original surface and plant roots with one spatial lookup, then fill the
//! opening with a lit mesh sampled at the same depth as the simulation.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use maps::Crater;
use std::collections::BTreeMap;
use woods::{byte, pattern};

const SIDE: usize = 128;

pub(super) fn mask(holes: &[Crater]) -> Image {
    // One texel per cell stores the first circle and a link to overflow
    // texels. The shader only walks circles touching the current cell.
    let width = SIDE;
    let mut pixels = vec![[0u32; 4]; width * width];
    let cell =
        |p: f32| (((p / maps::PLAYABLE_SIZE as f32 + 0.5) * SIDE as f32) as usize).min(SIDE - 1);
    for c in holes {
        let [x, z] = c.pos.map(|v| cell(v - c.radius));
        let [u, w] = c.pos.map(|v| cell(v + c.radius));
        for j in z..=w {
            for i in x..=u {
                let index = i + j * SIDE;
                let prev = pixels[index];
                let next = if prev[2] != 0 {
                    pixels.push(prev);
                    (pixels.len() - 1) as u32
                } else {
                    0
                };
                pixels[index] = [
                    c.pos[0].to_bits(),
                    c.pos[1].to_bits(),
                    c.radius.powi(2).to_bits(),
                    next,
                ];
            }
        }
    }
    let height = pixels
        .len()
        .div_ceil(width)
        .max(2 * SIDE)
        .next_power_of_two();
    pixels.resize(width * height, [0; 4]);
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels
            .into_iter()
            .flatten()
            .flat_map(u32::to_le_bytes)
            .collect(),
        TextureFormat::Rgba32Uint,
        RenderAssetUsages::all(),
    )
}

#[derive(Default)]
pub(super) struct Ground {
    holes: Vec<Crater>,
    tiles: BTreeMap<[i32; 2], (Vec<Crater>, Vec<Entity>)>,
}

impl Ground {
    pub(super) fn update(
        &mut self,
        g: &Game,
        changed: bool,
        mut replace: impl FnMut(Vec<Entity>, Geometry) -> Vec<Entity>,
    ) -> Option<Image> {
        let holes = if g.in_match() {
            g.state().terrain.craters()
        } else {
            &[]
        };
        if !changed && self.holes == holes {
            return None;
        }
        let image = (self.holes != holes).then(|| mask(holes));
        self.holes = holes.to_vec();
        let mut tiles = BTreeMap::<_, Vec<_>>::new();
        // The rim can cross a tile boundary. Track neighbouring cuts
        // there too, but emit each bowl only on its centre tile.
        let tile = |x: f32| (x / 400.).floor() as i32;
        for &c in holes {
            let reach = c.radius + 1.6 * Crater::MAX_RADIUS;
            let [x, z] = c.pos.map(|v| tile(v - reach));
            let [u, w] = c.pos.map(|v| tile(v + reach));
            for j in z..=w {
                for i in x..=u {
                    tiles.entry([i, j]).or_default().push(c);
                }
            }
        }
        self.tiles.retain(|key, (old, ids)| {
            if !changed && tiles.get(key) == Some(old) {
                tiles.remove(key);
                true
            } else {
                replace(std::mem::take(ids), Geometry::default());
                false
            }
        });
        for (key, group) in tiles {
            let mut geo = Geometry {
                grain_scale: Some(3600.),
                ..default()
            };
            for &hole in &group {
                if hole.pos.map(tile) == key {
                    bowl(&mut geo.land, g.map(), hole);
                }
            }
            if !geo.land.points.is_empty() {
                self.tiles.insert(key, (group, replace(vec![], geo)));
            }
        }
        image
    }
}

fn bowl(mesh: &mut Batch, map: &Map, hole: Crater) {
    const SIDES: i32 = 36;
    let centre = Vec2::from(hole.pos);
    let seed = pattern(centre.floor().as_ivec2());
    let point_at = |p: Vec2, rise: f32| point(p, map.height(p.into()) + rise) / water::METRES;
    let floor = point_at(centre, 0.);
    let spoke = |i| {
        let key = pattern(ivec2(seed as i32, i));
        let ray = Vec2::from_angle(-std::f32::consts::TAU * i as f32 / SIDES as f32);
        let jag = byte(key, 0);
        let soil = 0.83 + byte(key, 1) * 0.34;
        let lip = (0.04 * hole.radius).min(0.6) * (0.65 + jag);
        let ring = |fraction: f32, h: f32, colour| {
            let p = centre + ray * (fraction * hole.radius);
            // A neighbouring excavation can cut through this rim.
            let extra = (map.crater_depth(p.into()) - hole.depth(p.into())).max(0.);
            let cut = (extra / 0.55).min(1.);
            (
                point_at(p, h * (1. - cut) - 0.15 * cut),
                tint(mix(colour, 0x33281e, cut), soil),
            )
        };
        [
            ring(0.26 + jag * 0.12, 0.01, 0x322923),
            ring(0.52 + byte(key, 2) * 0.16, 0.02, 0x534031),
            ring(0.82 + jag * 0.04, lip * 0.4, 0x684834),
            ring(0.96 + jag * 0.06, lip, 0x856548),
            ring(1.05 + byte(key, 2) * 0.26, -0.06, 0x513f33),
        ]
    };
    let mut a = spoke(0);
    for i in 1..=SIDES {
        let b = spoke(i % SIDES);
        mesh.colored_tri(floor, a[0].0, b[0].0, [0x27211c, a[0].1, b[0].1]);
        for k in 1..a.len() {
            let [(p, c), (q, d), (r, e), (s, f)] = [a[k - 1], a[k], b[k], b[k - 1]];
            mesh.colored_tri(p, q, r, [c, d, e]);
            mesh.colored_tri(p, r, s, [c, e, f]);
        }
        a = b;
    }
    // Loose clods beyond the torn rim. Break up the silhouette in short
    // outward streaks rather than a second continuous ring of soil.
    for i in 0..52 {
        let key = pattern(ivec2(i, seed as i32));
        let dir = Vec2::from_angle(std::f32::consts::TAU * byte(key, 0));
        let reach = byte(key, 1);
        let size = (0.015 + byte(key, 2) * 0.043) * hole.radius * (1. - 0.65 * reach);
        let p = centre + dir * hole.radius * (1.08 + 0.45 * reach);
        if map.cleared(p.into()) || map.shore(p.into()) < 0. {
            continue;
        }
        let axis = dir * size;
        let a = point_at(p - axis * 1.25, 0.09);
        let b = point_at(p + axis.perp() * 0.6, 0.09);
        let c = point_at(p + axis, 0.09);
        let d = point_at(p - axis.perp() * 0.55, 0.09);
        let top = point_at(p, 0.12 + 0.52 * size);
        let clay = tint(0x654836, 0.66 + byte(key, 3) * 0.62);
        for (left, right) in [(a, b), (b, c), (c, d), (d, a)] {
            mesh.tri(left, right, top, clay);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_destruction_mask_keeps_both_holes_across_cell_edges() {
        let holes = [-4., 4.].map(|x| Crater {
            pos: [x, 0.],
            radius: 8.,
        });
        let bytes = mask(&holes).data.unwrap();
        let word = |pixel: usize, channel: usize| {
            let start = pixel * 16 + channel * 4;
            u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        };
        for row in [SIDE / 2 - 1, SIDE / 2] {
            for col in [SIDE / 2 - 1, SIDE / 2] {
                let cell = row * SIDE + col;
                assert_eq!(f32::from_bits(word(cell, 0)), 4.);
                let next = word(cell, 3) as usize;
                assert!(next >= SIDE * SIDE);
                assert_eq!(f32::from_bits(word(next, 0)), -4.);
                assert_eq!(word(next, 3), 0);
            }
        }
    }
}
