//! The rock shelf belongs to the same streamed tiles as the ground cover.
//! Spacing and submergence use playable metres, including on the larger art map.
use super::*;
use water::METRES;
use woods::{byte, pattern};

impl Board {
    pub(super) fn foreshore(&self, mesh: &mut Batch, tile: IVec2) {
        // Only sample the 100 m cells along a natural shore. Keep the same
        // jittered sites across tile boundaries and both fine detail levels.
        const SIDE: i32 = 40;
        let tile_centre = (tile.as_vec2() * 2. + 1.) * self.scale;
        let gates: Vec<_> = self
            .map
            .reservoirs
            .iter()
            .filter_map(|lake| {
                let origin = Vec2::from(lake.dam(self.scale));
                // Keep the spillways clear, but allow scree to wrap around
                // the solid abutments at either end.
                let size = vec2(reservoirs::half_width(lake) - 7., 39.);
                let area = Rect::from_center_half_size(origin, size);
                area.inflate(self.scale)
                    .contains(tile_centre)
                    .then_some(area)
            })
            .collect();
        for z in 0..4 {
            for x in 0..4 {
                let cell = tile * 4 + ivec2(x, z);
                let centre = (cell.as_vec2() + 0.5) * 0.5;
                if !self.map.bank_cell(self.pos(centre)) && self.shore(centre).abs() > 0.55 {
                    continue;
                }
                for j in 0..SIDE {
                    for i in 0..SIDE {
                        let site = cell * SIDE + ivec2(i, j);
                        let seed = pattern(site);
                        let p = (site.as_vec2() + vec2(byte(seed, 0), byte(seed, 1)))
                            * (0.5 / SIDE as f32);
                        let d = self.shore(p) * METRES;
                        if (-12.0..36.).contains(&d)
                            && self.distance_to_road(p) > maps::ROAD_RADIUS + 0.03
                            && !gates.iter().any(|area| area.contains(p * self.scale))
                        {
                            self.scree(mesh, p, d, seed);
                        }
                    }
                }
            }
        }
    }

    fn scree(&self, mesh: &mut Batch, p: Vec2, d: f32, seed: u32) {
        // Outcrops share a strike. In sheltered reaches only a few stones
        // break the surface. Loose chips fan out onto the bank behind them.
        let beds = grain::pigment(p / 16., 64, 64);
        let weather = grain::pigment(p / 16., 256, 256);
        let mass = (0.54 + beds * 1.34 + 0.72 * weather).clamp(0., 1.);
        let edge = blend(1. - d.abs() / (3. + mass * 10.));
        let key = pattern(ivec2(seed as i32, 261));
        if byte(seed, 2) >= (0.48 + mass) * edge {
            // Drier turf and loose stone in pockets above the high water mark.
            let soil = grain::pigment(p / 8., 256, 256);
            let density = (0.29 - weather * 0.93 + soil * 0.74) * blend((36. - d) / 12.);
            if d > 6. && byte(key, 1) < density && self.open_scrub_site(p) {
                let radius = 0.7 + 1.85 * byte(seed, 3);
                let axis = Vec2::from_angle(byte(key, 0) * std::f32::consts::TAU);
                if byte(key, 2) < 0.21 {
                    let shade = mix(self.paint.cliff, 0xa6906a, 0.52);
                    let base = point(p, self.surface(p));
                    slab(mesh, base, axis * (radius / METRES), shade, seed, base.y);
                } else {
                    self.brush(mesh, p, seed, radius / METRES);
                }
                self.sedge(mesh, p + axis * (radius / METRES), key);
            } else if d > 3. && d < 15. && byte(key, 2) < 0.26 {
                self.sedge(mesh, p, key);
            }
            return;
        }
        let angle = 0.23 + beds * 1.65 + byte(key, 0) * 0.77;
        let radius = 0.32
            + (0.54 + mass * 3.5) * byte(seed, 3).powi(2)
            + (0.96 + 0.66 * byte(key, 3)) * edge;
        let axis = Vec2::from_angle(angle) * (radius / METRES);
        let colour = mix(self.paint.cliff, 0xa78c60, 0.22 + 0.46 * byte(key, 2));
        let shade = tint(colour, 0.5 + 0.64 * byte(seed, 1));
        let sea = -7. / self.scale;
        let base = sea.lerp(self.surface(p), blend((d + 5.) / 6.));
        slab(mesh, point(p, base), axis, shade, key, sea);
        if byte(key, 1) < 0.45 {
            let q = p + axis.perp() * (0.56 + byte(key, 2) * 0.5);
            let d = self.shore(q) * METRES;
            let base = sea.lerp(self.surface(q), blend((d + 4.) / 5.));
            slab(
                mesh,
                point(q, base),
                axis * (0.17 + byte(seed, 1) * 0.37),
                shade,
                seed,
                sea,
            );
        }
    }
}

// The submerged toe is wider than the fractured top, with a dark seam
// where it meets the ground. Draw the facets in the existing tile batch.
fn slab(mesh: &mut Batch, base: Vec3, axis: Vec2, shade: u32, seed: u32, sea: f32) {
    let radius = axis.length();
    let width = radius * (0.38 + 0.47 * byte(seed, 1));
    let summit = base.y + 0.09 / METRES + width * (0.22 + 0.51 * byte(seed, 3));
    let foot = (base.y - radius * 0.56).min(sea) - 0.1 / METRES;
    let start = mesh.points.len();
    let crown = point(base.xz() + axis * 0.08, summit);
    let rim = |n: i32| {
        let k = pattern(ivec2(seed as i32, n));
        let ray = Vec2::from_angle(-std::f32::consts::TAU * n as f32 / 6.);
        let extent = (0.68 + byte(k, 1) * 0.54) * ray * vec2(1., width / radius);
        let offset = axis.rotate(extent);
        let toe = point(base.xz() + offset, foot);
        let bevel = 0.43 + byte(k, 0) * 0.43;
        let top = point(
            base.xz() + offset * bevel,
            summit - width * (0.07 + byte(k, 3) * 0.32),
        );
        (toe, top)
    };
    let dark = tint(shade, 0.39);
    let light = tint(shade, 1.21);
    let (mut a, mut b) = rim(0);
    for n in 1..=6 {
        let (c, e) = rim(n % 6);
        mesh.gradient(a, c, e, b, dark, shade);
        mesh.colored_tri(b, e, crown, [shade, shade, light]);
        (a, b) = (c, e);
    }
    mesh.rock(start);
    mesh.root(start, base.xz());
}

#[test]
fn low_cover_reaches_towards_the_tree_line_in_broken_patches() {
    let board = Board::new(0);
    let mut mesh = Batch::default();
    board.foreshore(&mut mesh, ivec2(1, -9));
    let mut covered = std::collections::HashSet::new();
    for [x, y, z] in mesh.points {
        let p = vec2(x, z);
        let d = board.shore(p) * METRES;
        if (21.0..35.).contains(&d) && y > board.surface(p) {
            assert!((y - board.surface(p)) * METRES < 2.);
            assert!(board.distance_to_road(p) > maps::ROAD_RADIUS);
            covered.insert((p * (METRES / 5.)).floor().as_ivec2());
        }
    }
    assert!(covered.len() > 30, "only {} occupied cells", covered.len());
}

#[test]
fn water_in_front_of_the_spill_gates_stays_clear() {
    let board = Board::new(0);
    let mut mesh = Batch::default();
    board.foreshore(&mut mesh, ivec2(1, -9));
    let dam = Vec2::from(board.map.reservoirs[6].dam(board.scale));
    for [x, _, z] in mesh.points {
        let d = (vec2(x, z) * board.scale - dam).abs();
        assert!(d.x > 177. || d.y > 23., "scree at gate {d:?}");
    }
}
