//! Woodland is part of the authored cover map. The strategic view shows a
//! low, continuous layer of undergrowth. Streaming adds metre-sized trees in
//! small stands above it using the simulation’s exact trunk positions.
use super::*;

// A fixed spatial hash keeps panning, cache eviction and LOD changes from
// moving the trees. Only decoration varies within the original groves.
fn pattern(cell: IVec2) -> u32 {
    let key = (cell.x as u32).wrapping_mul(0x9e37_79b9) ^ (cell.y as u32).wrapping_mul(0x85eb_ca77);
    let n = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
    n ^ (n >> 15)
}
fn byte(seed: u32, index: u32) -> f32 {
    ((seed >> (index * 8)) & 255) as f32 / 255.
}

// The contour follows the signed cover value on a continuous triangle
// mesh. Trim only the triangles straddling a clearing or a woodland edge.
#[derive(Clone, Copy)]
struct Canopy {
    point: Vec3,
    shade: u32,
    cover: f32,
}

impl Canopy {
    fn edge(self, other: Self) -> Self {
        let t = self.cover / (self.cover - other.cover);
        Self {
            point: self.point.lerp(other.point, t),
            shade: mix(self.shade, other.shade, t),
            cover: 0.,
        }
    }

    fn draw(mesh: &mut Batch, triangle: [Self; 3]) {
        let mut draw = |[a, b, c]: [Self; 3]| {
            mesh.colored_tri(a.point, b.point, c.point, [a.shade, b.shade, c.shade])
        };
        let inside = triangle.map(|p| p.cover > 0.);
        match inside.iter().filter(|&&v| v).count() {
            0 => return,
            3 => return draw(triangle),
            _ => {}
        }
        // Put the single vertex on one side of the contour first.
        let i = if inside[1] == inside[2] {
            0
        } else if inside[0] == inside[2] {
            1
        } else {
            2
        };
        let [a, b, c] = [i, (i + 1) % 3, (i + 2) % 3].map(|k| triangle[k]);
        let (p, q) = (a.edge(b), a.edge(c));
        if inside[i] {
            draw([a, p, q]);
        } else {
            draw([p, b, c]);
            draw([p, c, q]);
        }
    }
}

impl Board {
    fn district_near(&self, position: Vec2, margin: f32) -> bool {
        self.map.buildings.iter().any(|site| {
            let delta = (Vec2::from(site.pos) - position).abs();
            delta
                .cmplt(Vec2::from(site.clearing()) * 0.5 + Vec2::splat(margin))
                .all()
        })
    }

    fn open_scrub_site(&self, p: Vec2) -> bool {
        let pos = Vec2::from(self.pos(p));
        if self.map.cover(pos.to_array()) > 0.17
            || self.shore(p) * self.scale < 14.
            || self.district_near(pos, 27.)
        {
            return false;
        }
        if near_lane(self.map, pos, false, 25.)
            || near_lane(self.map, pos, true, 17.)
            || self.rail_intersects(Rect::from_center_size(pos, Vec2::ZERO), 3.)
        {
            return false;
        }
        !self
            .map
            .entries
            .iter()
            .flatten()
            .any(|&[x, z]| pos.x.abs() >= x.abs() && (pos.y - z).abs() < 50.)
    }

    pub(super) fn scrub(&self, mesh: &mut Batch, tile: IVec2, detail: bool) {
        if tile.min_element() < -25 || tile.max_element() >= 25 {
            return;
        }
        let metre = 1. / self.scale;
        const CELLS: i32 = 28;
        for z in 0..CELLS {
            for x in 0..CELLS {
                let cell = tile * CELLS + ivec2(x, z);
                let seed = pattern(cell);
                let size = byte(seed, 2);
                if !detail && size < 0.75 {
                    continue;
                }
                let centre =
                    (cell.as_vec2() + Vec2::splat(0.1) + vec2(byte(seed, 0), byte(seed, 1)) * 0.8)
                        * (2. / CELLS as f32);
                if !self.open_scrub_site(centre) {
                    continue;
                }
                let shore = self.shore(centre) * self.scale;
                let stony = shore < 145. || self.surface(centre) > 3. || byte(seed, 3) < 0.23;
                let [shadow, sun] = if stony {
                    let rock = mix(self.paint.cliff, self.paint.floor[2], byte(seed, 0) * 0.4);
                    [tint(rock, 0.63), tint(rock, 1.32)]
                } else {
                    let lichen = mix(self.paint.pine[1], self.paint.floor[2], byte(seed, 0));
                    [tint(lichen, 0.75), tint(lichen, 1.26)]
                };
                let angle = Vec2::from_angle(byte(seed, 1) * std::f32::consts::TAU);
                let at = |x: f32, z: f32, h: f32| {
                    let p = centre + angle.rotate(vec2(x, z)) * metre;
                    point(p, self.surface(p) + h * metre)
                };
                // Low, wind-swept faces hug the slope even on steep banks.
                // Preserve the larger stones when fine tufts fade from view.
                let r = 1. + size * 2.6;
                let crest = if stony { 0.8 * r } else { 0.55 * r };
                let [a, b, c, d] = [
                    at(-r, 0., 0.12),
                    at(-r * 0.25, r * 0.7, 0.12),
                    at(1.3 * r, 0., 0.12),
                    at(0., -r * 0.82, 0.12),
                ];
                let peak = at(-0.22 * r, -0.15 * r, crest);
                mesh.tri(a, b, peak, shadow);
                mesh.tri(b, c, peak, tint(shadow, 1.18));
                mesh.tri(c, d, peak, sun);
                mesh.tri(d, a, peak, tint(sun, 0.86));
                if !detail {
                    continue;
                }
                for (dx, dz, k) in [(-1.35, 0.84, 0.57), (1.92, -0.39, 0.39)] {
                    let (x, z, u) = (dx * r, dz * r, k * r);
                    let top = at(x, z, crest * k);
                    let a = at(x - u, z - 0.55 * u, 0.08);
                    let b = at(x, z + u, 0.08);
                    let c = at(x + 1.32 * u, z - 0.5 * u, 0.08);
                    mesh.tri(a, b, top, shadow);
                    mesh.tri(b, c, top, tint(sun, 0.76));
                    mesh.tri(c, a, top, sun);
                }
                // Pale grass tufts and rusty sedge beside the darker masses.
                let straw = match self.id {
                    3 => 0xc0c6be,
                    1 | 2 => 0xb58361,
                    _ => 0xb3a16b,
                };
                for (dx, dz) in [(-0.9, -0.7), (1.03, 0.53), (0.24, 1.24)] {
                    let q = centre + angle.rotate(vec2(dx, dz)) * r * metre;
                    let blade = |x: f32, z: f32, h: f32| {
                        let p = q + vec2(x, z) * metre;
                        point(p, self.surface(p) + h * metre)
                    };
                    let base = blade(0., 0., 0.06);
                    mesh.tri(
                        blade(-0.63, 0., 0.06),
                        base,
                        blade(0.22 * dx - 0.7, -0.3, 0.54 + size),
                        tint(straw, 0.85),
                    );
                    mesh.tri(
                        base,
                        blade(0.71, 0., 0.06),
                        blade(0.22 * dx + 0.32, -0.3, 0.54 + size),
                        straw,
                    );
                }
            }
        }
    }

    fn woodland(&self, p: Vec2) -> f32 {
        let pos = self.pos(p);
        let cover = self.map.cover(pos);
        if cover < 0.04
            || self.distance_to_road(p) <= maps::ROAD_RADIUS
            || self.shore(p) * self.scale < 16.
            || self.district_near(Vec2::from(pos), 14.)
            || near_lane(self.map, Vec2::from(pos), true, 10.)
        {
            return 0.;
        }
        cover
    }

    fn canopy(&self, key: IVec2) -> Canopy {
        // Move shared vertices along the original slope. Vertices on the
        // edge of a terrain triangle must stay on that edge.
        let seed = pattern(key);
        let (i, j) = (key.x.rem_euclid(3), key.y.rem_euclid(3));
        let dx = if i == 0 {
            0.
        } else {
            0.42 * (byte(seed, 0) - 0.5)
        };
        let dz = if i == j {
            dx
        } else if j == 0 {
            0.
        } else {
            0.42 * (byte(seed, 1) - 0.5)
        };
        let p = (key.as_vec2() + vec2(dx, dz)) / 6.;
        let wave = (p.x * 2.9 + p.y * 2.2).sin() * (p.y * 4.7 - p.x).cos();
        let cover = self.woodland(p) - (0.19 + 0.12 * wave + 0.25 * byte(seed, 2));
        let [dark, light] = self.paint.pine;
        let shade = mix(dark, light, 0.31 + 0.21 * wave + 0.43 * byte(seed, 3));
        let height = self.surface(p);
        Canopy {
            // The wash of forest colour beneath the trees must also sit
            // beneath the paved roads where a lane crosses a clearing.
            point: point(p, height + 0.15 / self.scale),
            shade: self.park_shade(p, tint(shade, 0.89 * self.exposure(p, height))),
            cover,
        }
    }

    pub(super) fn woods(&self, mesh: &mut Batch) {
        // Split each terrain triangle into nine. Share the colour and
        // vertex position between adjacent faces to avoid a checkerboard.
        for j in -100..100 {
            for i in -100..100 {
                let centre = vec2(i as f32, j as f32) * 0.5 + Vec2::splat(0.25);
                if self.map.cover(self.pos(centre)) < 0.01 {
                    continue;
                }
                let corner = ivec2(i, j) * 3;
                let patch: [Canopy; 16] = std::array::from_fn(|k| {
                    self.canopy(corner + ivec2(k as i32 % 4, k as i32 / 4))
                });
                for row in 0..3 {
                    for col in 0..3 {
                        let k = row * 4 + col;
                        let [nw, sw, se, ne] = [k, k + 4, k + 5, k + 1].map(|idx| patch[idx]);
                        Canopy::draw(mesh, [nw, sw, se]);
                        Canopy::draw(mesh, [nw, se, ne]);
                    }
                }
            }
        }
    }

    pub(super) fn trees(&self, mesh: &mut Batch, tile: IVec2, detail: bool) {
        let lower = tile.as_vec2() * 2.;
        let upper = lower + 2.;
        if lower.min_element() < -50. || upper.max_element() > 50. {
            return;
        }
        let u = self.scale.recip();
        self.map.visit_trees(
            lower * self.scale,
            upper * self.scale,
            detail,
            |pos, key, birch| {
                let p = pos * u;
                if !birch {
                    self.pine(mesh, p, key, detail);
                    return;
                }
                let high = byte(key, 2);
                let h = (6. + high * 13.) * u;
                let base = point(p, self.surface(p));
                let r = (2.9 + high * 3.4) * u;
                let leaf = mix(
                    self.paint.pine[1],
                    if self
                        .map
                        .park_at(pos.into())
                        .is_some_and(maps::Park::is_forest)
                    {
                        0x4f753f
                    } else {
                        0x938454
                    },
                    byte(key, 1) * 0.87,
                );
                mesh.taper(base - Vec3::Y * u, 0.6 * u, 0.23 * u, h * 0.75, 3, 0x695449);
                mesh.taper(
                    base + Vec3::Y * h * 0.36,
                    r * 0.63,
                    r,
                    h * 0.33,
                    5,
                    tint(leaf, 0.7),
                );
                mesh.taper(base + Vec3::Y * h * 0.69, r, 0., h * 0.31, 5, leaf);
            },
        );
    }

    fn pine(&self, mesh: &mut Batch, p: Vec2, seed: u32, detail: bool) {
        let size = byte(seed, 2);
        let height = (13. + 20. * size) / self.scale;
        let radius = (3.25 + 2.35 * size + 1.13 * byte(seed, 1)) / self.scale;
        let ground = point(p, self.surface(p));
        let up = Vec3::Y * height;
        let crown = mix(self.paint.pine[0], self.paint.pine[1], byte(seed, 3));
        if !detail {
            // At a few pixels per tree just the camera-facing silhouette
            // remains. It has the same root, apex, hue and physical width.
            let stem = ground + up * 0.21 + Vec3::Z * radius;
            let across = Vec3::X * radius;
            mesh.tri(stem - across, stem + across, ground + up, crown);
            return;
        }
        let snow = if self.id == 3 {
            mix(crown, 0xc1d1df, 0.65 + size * 0.25)
        } else {
            tint(crown, 1.25)
        };
        // Twelve triangles per tree. Sink the foot through the leaf litter.
        mesh.taper(
            ground - Vec3::Y / self.scale,
            0.62 / self.scale,
            0.,
            height * 0.75,
            3,
            0x493630,
        );
        mesh.taper(
            ground + up * 0.21,
            radius,
            0.,
            height * 0.68,
            4,
            tint(crown, 0.81),
        );
        let base = ground + up * 0.51;
        mesh.taper(base, radius * 0.68, 0., (ground + up).y - base.y, 5, snow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_uses_a_low_canopy_instead_of_kilometre_high_trees() {
        let b = Board::new(0);
        let mut mesh = Batch::default();
        b.woods(&mut mesh);
        let max = mesh
            .points
            .iter()
            .map(|&[x, h, z]| (h - b.surface(vec2(x, z))) * b.scale)
            .fold(0., f32::max);
        assert!(!mesh.points.is_empty());
        assert!(max <= 1., "canopy {max} m above terrain");
        let off_grid = mesh
            .points
            .iter()
            .filter(|p| (6. * p[0] - (6. * p[0]).round()).abs() > 0.02)
            .count();
        assert!(
            off_grid > mesh.points.len() / 4,
            "forest must have irregular outlines"
        );
    }
    #[test]
    fn intermediate_trees_match_the_close_forest() {
        for id in 0..maps::COUNT {
            let b = Board::new(id);
            let mut near = Batch::default();
            let mut far = Batch::default();
            let tile = (Vec2::from(b.map.groves[0].pos) / (2. * b.scale))
                .floor()
                .as_ivec2();
            b.trees(&mut near, tile, true);
            b.trees(&mut far, tile, false);
            let n = far.points.len() / 3;
            assert!(n > 50 && n <= 1450, "{} trees on {}", n, b.map.name);
            assert!(near.points.len() / 3 <= 41_000);
            if id == 0 {
                assert!(
                    near.points.len() / (3 * 12) > 2700,
                    "need over 2,700 trees per dense tile"
                );
            }
            let tips: std::collections::HashSet<_> = near
                .points
                .as_chunks::<36>()
                .0
                .iter()
                .map(|tree| tree[35].map(f32::to_bits))
                .collect();
            assert_eq!(tips.len() * 36, near.points.len());
            for billboard in far.points.as_chunks::<3>().0 {
                let apex = Vec3::from(billboard[2]);
                assert!(tips.contains(&billboard[2].map(f32::to_bits)));
                let diameter = (billboard[1][0] - billboard[0][0]) * b.scale;
                let height = (apex.y - b.surface(apex.xz())) * b.scale;
                assert!((6.0..=14.0).contains(&diameter), "{diameter} m");
                assert!((12.0..=34.0).contains(&height), "{height} m");
                let site = b.pos(apex.xz());
                assert!(b.map.cover(site) > 0. && b.map.shore(site) > 0.);
                assert!(!b.map.road(site));
            }
        }
    }

    #[test]
    fn heath_keeps_the_central_road_and_settlements_clear() {
        let board = Board::new(0);
        let mut near = Batch::default();
        let mut far = Batch::default();
        // A road crosses the southern edge of this patch of heath.
        let tile = ivec2(-22, -1);
        board.scrub(&mut near, tile, true);
        board.scrub(&mut far, tile, false);
        assert!(!far.points.is_empty());
        assert!(far.points.len() < near.points.len());
        assert!(far.points.len() / 3 < 1300 && near.points.len() / 3 < 16_000);
        for &[x, h, z] in near.points.iter().chain(&far.points) {
            let p = vec2(x, z);
            let site = board.pos(p);
            let height = (h - board.surface(p)) * board.scale;
            assert!((-0.1..=5.0).contains(&height), "{height}");
            assert!(site[1].abs() > 20.);
            assert!(board.map.shore(site) > 0.);
            assert!(board.map.cover(site) < 0.25);
            for b in &board.map.buildings {
                let gap = (Vec2::from(site) - Vec2::from(b.pos)).abs() - Vec2::from(b.size) * 0.5;
                assert!(gap.max_element() > 14.);
            }
        }
    }
}

#[test]
fn park_trailheads_have_dense_mixed_woodland_and_open_visitor_paths() {
    let b = Board::new(0);
    let centre = Vec2::from(b.map.parks[0].centre(b.scale));
    let mut crowns = 0;
    let tile = (centre / (2. * b.scale)).floor().as_ivec2();
    for dx in -1..=0 {
        for dy in -1..=0 {
            let mut mesh = Batch::default();
            b.trees(&mut mesh, tile + ivec2(dx, dy), true);
            for &[x, y, z] in &mesh.points {
                let p = vec2(x, z);
                let delta = p * b.scale - centre;
                if delta.length() < 190. && (y - b.surface(p)) * b.scale > 6. {
                    assert!(delta.length() > 45.);
                    crowns += 1;
                }
            }
        }
    }
    assert!(
        crowns > 4800,
        "only {crowns} canopy vertices around ranger station"
    );
}

#[test]
fn rendered_trunks_are_solid_and_block_sight_on_the_ground() {
    let b = Board::new(0);
    let mut mesh = Batch::default();
    let tile = (Vec2::from(b.map.groves[0].pos) / (2. * b.scale))
        .floor()
        .as_ivec2();
    b.trees(&mut mesh, tile, false);
    assert!(mesh.points.len() > 90);
    for triangle in mesh.points.as_chunks::<3>().0 {
        let [x, _, z] = triangle[2];
        let [x, z] = b.pos(vec2(x, z));
        assert!(!b.map.walkable([x, z]), "tree at {x} {z}");
        assert!(!b.map.clear_sight([x - 10., z], [x + 10., z]));
    }
}
