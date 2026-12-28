//! Woodland follows the authored cover map. Above a continuous understorey
//! the tallest trees break the skyline, giving way to the full stands at
//! close range. Both levels use the simulation's trunk positions.
use super::*;

// A fixed spatial hash keeps panning, cache eviction and LOD changes from
// moving the trees. Only decoration varies within the original groves.
pub(super) fn pattern(cell: IVec2) -> u32 {
    let key = (cell.x as u32).wrapping_mul(0x9e37_79b9) ^ (cell.y as u32).wrapping_mul(0x85eb_ca77);
    let n = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
    n ^ (n >> 15)
}
pub(super) fn byte(seed: u32, index: u32) -> f32 {
    ((seed >> (index * 8)) & 255) as f32 / 255.
}

// Shade the low layer once, independently of the number of stands in view.
// At sector zoom most of the individual trees are subpixel, so retain both
// the dappled light between boughs and the larger clumps of regrowth.
pub(super) const REPEAT: f32 = 1024.;
pub(super) const RIM_CUTOFF: f32 = 0.16;
// Stop at the point where the silhouette covers under three pixels.
// The span cap also bounds the number of live stands on 4K displays.
pub(super) const CROWN_LIMIT: f32 = 5.8;
pub(super) const CROWN_SPAN: f32 = 12_000.;

#[cfg(test)]
const DISTANT_VERTICES: usize = 3 * (4 + 5);

fn foliage(p: Vec2) -> f32 {
    use grain::pigment;
    let flecks = pigment(p, 256, 256);
    let leaves = pigment(p, 128, 128);
    // Give neighbouring crowns a shared edge. Their scalloped sides
    // should remain legible once the separate tree meshes recede.
    let q = p * 48. + vec2(flecks, leaves) * 0.16;
    let mut sun = 0.0f32;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let cell = q.floor().as_ivec2() + ivec2(dx, dz);
            // Wrap the hash at the texture seam, but measure distance in
            // the original cell. Crowns overlap and face the northwest sun.
            let seed = pattern(cell.rem_euclid(IVec2::splat(48)));
            let centre = cell.as_vec2() + vec2(byte(seed, 0), byte(seed, 1));
            let d = (q - centre) / (0.54 + 0.32 * byte(seed, 2));
            let dome = (1. - d.length_squared()).max(0.).sqrt();
            let light = 0.72 + 0.36 * byte(seed, 3) - d.dot(vec2(0.55, 0.32));
            sun = sun.max(light * dome);
        }
    }
    // Keep the sloping sunlit faces at 2–4 pixels per crown. In the
    // coarser mips, light falls in pools across several trees at once.
    0.40 + 0.40 * sun
        + 0.36 * pigment(p, 16, 16)
        + 0.19 * pigment(p, 8, 8)
        + 0.08 * leaves
        + 0.04 * flecks
}

pub(super) fn texture() -> Image {
    let mut image = grain::tile::<512>(foliage);
    // Thin the rim between clumps of foliage, using the same filtered
    // pattern at every zoom. The interior stays above the alpha cutoff.
    for pixel in image.data.as_mut().unwrap().as_chunks_mut::<4>().0 {
        pixel[3] = pixel[0].max(64);
    }
    image
}

// A filtered height and normal field for the groups of trees visible
// between the branch meshes and the map view. Each crown has several
// overlapping boughs. Keep the highest surface at each texel so the
// seams between neighbours hold their shade as the light moves.
fn crown_sample(p: Vec2) -> [u8; 4] {
    use grain::pigment;
    let curl = vec2(pigment(p, 128, 128), pigment(p + 0.31, 128, 128));
    // Warp the grid over several crowns as well as within each tree.
    let drift = vec2(pigment(p, 16, 16), pigment(p + 0.39, 16, 16));
    let q = p * 32. + drift * 0.78 + curl * 0.25;
    let mut height = 0.;
    let mut normal = Vec2::ZERO;
    let mut tone = 0.5;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let cell = q.floor().as_ivec2() + ivec2(dx, dz);
            let seed = pattern(cell & IVec2::splat(31));
            let centre = cell.as_vec2() + 0.10 + vec2(byte(seed, 0), byte(seed, 1)) * 0.8;
            let local = q - centre;
            let span = 0.55 + 0.34 * byte(seed, 2);
            if local.length_squared() > span * span {
                continue;
            }
            let top = 0.73 + 0.26 * byte(seed, 3);
            let limbs = pattern((cell & IVec2::splat(31)) + ivec2(122, -56));
            let axis = Vec2::from_angle(byte(limbs, 0) * std::f32::consts::TAU);
            let mut branch = |v: Vec2, radius: f32, level: f32| {
                let d = (local - v * span) / (span * radius);
                let dome = (1. - d.length_squared()).max(0.).sqrt();
                let h = dome * top * level;
                if h > height {
                    height = h;
                    normal = d * 0.74 + local * 0.43;
                    tone = byte(limbs, 3);
                }
            };
            branch(Vec2::ZERO, 0.47 + 0.21 * byte(limbs, 1), 1.);
            let lateral = axis.perp();
            branch(axis * 0.49, 0.49, 0.87);
            branch(lateral * 0.46, 0.48, 0.66 + 0.27 * byte(limbs, 2));
            branch(-axis * 0.47, 0.51, 0.82);
            branch(-lateral * 0.47, 0.44, 0.77);
            branch((axis + lateral) * 0.38, 0.32, 0.72);
            branch((axis - lateral) * -0.36, 0.36, 0.76);
        }
    }
    [0.5 + normal.x * 0.5, 0.5 + normal.y * 0.5, height, tone].map(|v| (v * 255.).round() as u8)
}

pub(super) fn canopy_relief() -> Image {
    grain::rgba::<512>(crown_sample)
}

// The contour follows the signed cover value on a continuous triangle
// mesh. Trim only the triangles straddling a clearing or a woodland edge.
#[derive(Clone, Copy)]
struct Canopy {
    point: Vec3,
    normal: Vec3,
    shade: u32,
    cover: f32,
}

impl Canopy {
    fn edge(self, other: Self, board: &Board) -> Self {
        let t = self.cover / (self.cover - other.cover);
        let point = self.point.lerp(other.point, t);
        Self {
            point,
            normal: self.normal.lerp(other.normal, t).normalize(),
            shade: board.rim_colour(point.xz()),
            cover: 0.,
        }
    }

    fn draw(board: &Board, mesh: &mut Batch, triangle: [Self; 3]) {
        let mut draw = |[a, b, c]: [Self; 3]| {
            mesh.shaded_tri_alpha(
                [a.point, b.point, c.point],
                [a.shade, b.shade, c.shade],
                [a.normal, b.normal, c.normal],
                [a, b, c].map(|v| blend(v.cover * 4.)),
            )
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
        let (p, q) = (a.edge(b, board), a.edge(c, board));
        if inside[i] {
            draw([a, p, q]);
        } else {
            draw([p, b, c]);
            draw([p, c, q]);
        }
    }
}

impl Board {
    // The soil below the rim interpolates along the NW–SE diagonal.
    // Sample those same corners, including the finer grid at the banks.
    pub(super) fn rim_colour(&self, p: Vec2) -> u32 {
        let step = if self.map.bank_cell(self.pos(p)) {
            0.5 / maps::BANK_STEPS as f32
        } else {
            0.5
        };
        let cell = (p / step).floor();
        let f = p / step - cell;
        let corner = |d| self.ground_shading(self.landform((cell + d) * step)).0;
        let side = if f.x > f.y { Vec2::X } else { Vec2::Y };
        let t = f.max_element();
        let diagonal = mix(
            corner(side),
            corner(Vec2::ONE),
            f.min_element() / t.max(f32::EPSILON),
        );
        mix(corner(Vec2::ZERO), diagonal, t)
    }

    pub(super) fn district_near(&self, position: Vec2, margin: f32) -> bool {
        self.map.buildings.iter().any(|site| {
            let delta = (Vec2::from(site.pos) - position).abs();
            delta
                .cmplt(Vec2::from(site.clearing()) * 0.5 + Vec2::splat(margin))
                .all()
        })
    }

    pub(super) fn open_scrub_site(&self, p: Vec2) -> bool {
        if self.id == maps::airfield::BOARD
            && maps::airfield::outside((p * water::METRES).into()) <= 0.
        {
            return false;
        }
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
                // Let small growth collect in patches, with open ground
                // between them. Keep the same landmarks at both zooms.
                let group = pattern(cell + ivec2(37, -91));
                if size < 0.75 && byte(group, 0) > 0.48 + grain::pigment(centre / 16., 64, 64) {
                    continue;
                }
                if !self.open_scrub_site(centre) {
                    continue;
                }
                // A large tuft is still grass. Reserve stone for exposed
                // banks and steep, rocky high ground above the fields.
                let exposed = self.shore(centre) * self.scale < 145.
                    || (self.surface(centre) > 3. && self.gradient(centre).length() > 0.38);
                let has_outcrop = exposed && (size >= 0.75 || byte(group, 2) < 0.7);
                let radius = 0.6 + size * size * 2.9;
                if has_outcrop {
                    let axis = Vec2::from_angle(byte(group, 1) * std::f32::consts::TAU);
                    self.outcrop(mesh, centre, axis, radius, group);
                }
                if !detail {
                    continue;
                }
                if self.close_detail
                    && !exposed
                    && size > 0.4
                    && !regions::prepared(self.id, centre)
                {
                    self.grass_clump(mesh, centre, group);
                }
                // Some stones stand alone. Others trail loose fragments
                // and tufts, with the occasional patch of pure sedge.
                let fragments = if has_outcrop { (group >> 24) % 4 } else { 0 };
                let tufts = if has_outcrop {
                    (group >> 16) % 3
                } else {
                    1 + group % 3
                };
                for i in 0..fragments + tufts {
                    let key = pattern(ivec2(group as i32, i as i32 + 1));
                    let angle = Vec2::from_angle(byte(key, 0) * std::f32::consts::TAU);
                    let offset = radius * (0.83 + byte(key, 1) * 1.4);
                    let p = centre + angle * (offset * metre);
                    if i < fragments {
                        let r = radius * (0.17 + byte(key, 2) * 0.38);
                        self.outcrop(mesh, p, angle, r, key);
                    } else {
                        self.sedge(mesh, p, key);
                    }
                }
            }
        }
    }

    pub(super) fn outcrop(&self, mesh: &mut Batch, centre: Vec2, axis: Vec2, r: f32, seed: u32) {
        let shore = blend(1. - self.shore(centre) * self.scale / 145.);
        let mineral = mix(self.paint.cliff, 0x9e895f, 0.67 * shore);
        let shade = tint(mineral, 0.83 + byte(seed, 0) * 0.29);
        let height = 0.19 + 0.18 * byte(seed, 1);
        let width = 0.42 + 0.56 * byte(seed, 3);
        let at = |offset: Vec2, h: f32| {
            let p = centre + axis.rotate(offset * vec2(1., width)) * (r / self.scale);
            point(p, self.surface(p) + h / self.scale)
        };
        let peak = at(vec2(byte(seed, 2) - 0.5, 0.12), 0.13 + height * r);
        let sides = 4 + (seed >> 8) % 3;
        let rim = |i: u32| {
            let dir = Vec2::from_angle(-std::f32::consts::TAU * i as f32 / sides as f32);
            at(dir * (0.72 + 0.52 * byte(seed, i % 4)), 0.12)
        };
        let normal = |v: Vec3| {
            let side = (v.xz() - centre) * (self.scale / r);
            vec3(side.x, 1., side.y).normalize()
        };
        let base = tint(shade, 0.66);
        let mut a = rim(0);
        for i in 1..=sides {
            let b = rim(i % sides);
            mesh.shaded_tri(
                [a, b, peak],
                [base, base, shade],
                [normal(a), normal(b), Vec3::Y],
            );
            a = b;
        }
    }

    // Low windrows of grass in open pasture. Draw the tufts in patches
    // with occasional light seed heads, keeping the running lanes bare.
    pub(super) fn grass_clump(&self, mesh: &mut Batch, centre: Vec2, seed: u32) {
        let u = water::METRES.recip();
        let axis = Vec2::from_angle(byte(seed, 2) * std::f32::consts::PI);
        let straw = [0xc5ac68, 0xdea658, 0xc68a50, 0xc1c9d2, 0xc9b656][self.id];
        let leaf = [0x767e39, 0x928047, 0x916132, 0x869396, 0x8e8739][self.id];
        let root = tint(leaf, 0.56);
        let start = mesh.points.len();
        for i in 0..4 + (seed % 5) as i32 {
            let h = pattern(ivec2(i + 43, seed as i32));
            let spread = (byte(h, 0) - 0.5) * 8.;
            let p = centre + (axis * spread + axis.perp() * (byte(h, 1) - 0.5) * 2.8) * u;
            let colour = mix(leaf, straw, byte(seed, 1));
            if self.close_detail {
                // The outer tufts can reach four metres beyond the centre.
                // Keep each rooted independently for craters and wheel tracks.
                if !regions::prepared(self.id, p)
                    && !self.rail_intersects(Rect::from_center_size(p * self.scale, Vec2::ZERO), 3.)
                {
                    let base = point(p, self.surface(p) + 0.065 * u);
                    grass_blades(mesh, base, h, leaf, colour);
                }
                continue;
            }
            // The permanent clumps on the Red Hill cutting stay coarse.
            let base = point(p, self.surface(p) + 0.12 * u);
            let height = (0.46 + 0.54 * byte(h, 2)) * u;
            for j in -1..=1 {
                let dir = Vec2::from_angle(j as f32 * 1.1 + spread);
                let w = point(dir.perp(), 0.) * (0.16 * u);
                let tip = base + point(dir * (0.71 * u), height);
                mesh.shaded_tri_alpha(
                    [base - w, base + w, tip],
                    [root, leaf, if j == 0 { tint(colour, 1.31) } else { colour }],
                    [Vec3::Y; 3],
                    [11., 11., 11. + height],
                );
            }
        }
        if !self.close_detail {
            mesh.root(start, centre);
        }
    }

    pub(super) fn sedge(&self, mesh: &mut Batch, centre: Vec2, seed: u32) {
        let straw = match self.id {
            3 => 0xc0c6be,
            1 | 2 => 0xb58361,
            _ => 0xb3a16b,
        };
        let shade = mix(self.paint.floor[1], straw, 0.6 * byte(seed, 2));
        let base = point(centre, self.surface(centre) + 0.13 / self.scale);
        let axis = Vec2::from_angle(byte(seed, 0) * std::f32::consts::TAU);
        let side = point(axis.perp(), 0.);
        let forward = point(axis, 0.);
        let lean = byte(seed, 3) - 0.5;
        let tuft = mesh.points.len();
        let count = 2 + seed % 4;
        for j in 0..count {
            let spread = j as f32 / (count - 1) as f32 - 0.5;
            let height = (0.38 + byte(seed, j % 4) * 1.08) / self.scale;
            let root = base + side * spread * height * 0.44;
            let width = side * height * 0.16;
            let tip = root + (side * (spread + lean) + Vec3::Y + forward * 0.62) * height;
            mesh.shaded_tri_alpha(
                [root - width, root + width, tip],
                [shade, shade, tint(shade, 1.35)],
                [Vec3::Y; 3],
                [11., 11., 11. + height],
            );
        }
        mesh.root(tuft, centre);
    }

    fn woodland(&self, p: Vec2) -> f32 {
        let pos = self.pos(p);
        let cover = self.map.cover(pos);
        if cover < 0.04 {
            return 0.;
        }
        let verge = self.distance_to_road(p) - maps::ROAD_RADIUS;
        if verge <= 0.
            || self.shore(p) * self.scale < 16.
            || self.district_near(Vec2::from(pos), 14.)
            || near_lane(self.map, Vec2::from(pos), true, 10.)
        {
            return 0.;
        }
        // Taper the understorey into the lane and the cut edges of a
        // settlement without moving trunks or extending cover over roads.
        let margin = 34. + 24. * grain::pigment(p / 16., 32, 32);
        let road = 0.28 + 0.72 * blend(verge * self.scale / margin);
        let fringe = if self.district_near(Vec2::from(pos), 14. + margin) {
            0.58 + 0.48 * grain::pigment(p / 32., 64, 128)
        } else {
            1.
        };
        cover * road.min(fringe)
    }

    // Tone follows groups of mature or younger trees at both scales.
    fn stand_tone(&self, p: Vec2) -> f32 {
        let drift = grain::pigment(p / 32., 64, 64);
        let q = p + vec2(0.56, -0.27) * drift + Vec2::splat(self.id as f32 * 9.);
        grain::pigment(q / 64., 64, 128) + 0.46 * drift
    }

    // Keep the hue consistent between the baked floor, silhouettes and
    // close geometry. The warmer leaf tips pick up the local season.
    fn foliage_tone(&self, growth: f32) -> u32 {
        let [deep, pine] = self.paint.pine;
        let tips = [0x93ad51, 0x86a25e, 0xc48743, 0xa9c1bf, 0xabac55][self.id];
        mix(deep, mix(pine, tips, 0.55), growth)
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
        let density = self.woodland(p);
        let cover = density - (maps::WOODLAND_THRESHOLD + 0.13 * byte(seed, 2));
        // Mature stands, lighter regrowth and scattered glades. Keep the
        // floor on the same cover map as the individual tree trunks.
        let stand = self.stand_tone(p);
        let crowns = byte(seed, 3) - 0.5;
        let shade = self.foliage_tone(blend(0.56 + 0.86 * stand + 0.24 * crowns));
        let shade = mix(shade, self.paint.floor[0], 0.46 * (1. - density));
        let sun = 0.99 + 0.24 * stand + 0.055 * crowns;
        let height = self.surface(p);
        // Crowns lean towards the sky even on steep, shaded slopes.
        let gradient = self.gradient(p) * 0.55;
        let shade = self.park_shade(p, regions::heath(self.id, p, shade));
        let mut shade = tint(mix(shade, self.hillshade(p, height, shade), 0.78), sun);
        if (0. ..0.25).contains(&cover) {
            shade = mix(self.rim_colour(p), shade, blend(cover * 4.));
        }
        Canopy {
            // The wash of forest colour beneath the trees must also sit
            // beneath the paved roads where a lane crosses a clearing.
            point: point(p, height + 0.15 / self.scale),
            normal: vec3(-gradient.x, 1., -gradient.y).normalize(),
            shade,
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
                        Canopy::draw(self, mesh, [nw, sw, se]);
                        Canopy::draw(self, mesh, [nw, se, ne]);
                    }
                }
            }
        }
    }

    // Small overlapping sprays of leaves. Follow the ground across each
    // fan, leaving a dark skirt in contact with the soil.
    pub(super) fn brush(&self, mesh: &mut Batch, p: Vec2, seed: u32, radius: f32) {
        let moss = mix(
            self.paint.pine[0],
            self.paint.floor[2],
            0.26 + byte(seed, 2) * 0.48,
        );
        let top = tint(moss, 1.05 + byte(seed, 0) * 0.52);
        let dark = tint(moss, 0.38);
        let start = mesh.points.len();
        for i in 0..=(1 + seed % 2) {
            let k = pattern(ivec2(seed as i32, i as i32));
            let turn = std::f32::consts::TAU * byte(k, 2);
            let centre = p + Vec2::from_angle(turn) * (radius * i as f32 * 0.58);
            let r = radius * (0.75 + 0.35 * byte(k, 0)) / (1. + 0.33 * i as f32);
            let h = r * (0.24 + 0.32 * byte(k, 1));
            let peak = point(centre, self.surface(centre) + h);
            let rim = |j: i32| {
                let angle = turn - std::f32::consts::TAU * j as f32 / 9.;
                let key = pattern(ivec2(k as i32, j));
                let ray = Vec2::from_angle(angle);
                let q = centre + ray * r * (0.5 + 0.64 * byte(key, 1));
                let foot = point(q, self.surface(q) + h * (0.035 + byte(key, 2) * 0.15));
                (
                    foot,
                    point(ray, 0.74).normalize(),
                    mix(dark, moss, byte(key, 0)),
                )
            };
            let mut a = rim(0);
            for j in 1..=9 {
                let b = rim(j % 9);
                mesh.shaded_tri([a.0, b.0, peak], [a.2, b.2, top], [a.1, b.1, Vec3::Y]);
                a = b;
            }
        }
        mesh.crown(start, self.surface(p));
        mesh.root(start, p);
    }

    // Low ferns and fallen needles collect in the shelter of actual pines.
    // Reuse the sparse trunk list, so a bare stretch never spawns a thicket.
    pub(super) fn undergrowth(&self, mesh: &mut Batch, tile: IVec2) {
        let span = self.scale * 2.;
        let lo = tile.as_vec2() * span;
        self.map.visit_trees(lo, lo + span, false, |pos, key, _| {
            let seed = pattern(ivec2(key as i32, 7));
            if byte(seed, 0) > 0.44 || self.map.cover(pos.into()) < 0.3 {
                return;
            }
            let radius = 4. + byte(seed, 1) * 9.;
            if near_lane(self.map, pos, true, radius * 1.7)
                || self.map.shore(pos.into()) < 2. * radius
            {
                return;
            }
            let dir = Vec2::from_angle(std::f32::consts::TAU * byte(seed, 2));
            let at = |x: f32, z: f32, h: f32| {
                let p = (pos + dir.rotate(vec2(x, z)) * radius) / self.scale;
                point(p, self.surface(p) + h / self.scale)
            };
            let moss = mix(self.paint.pine[1], self.paint.floor[2], byte(seed, 3));
            let leaf = tint(moss, 1.19);
            let edge = tint(self.paint.pine[0], 0.85);
            let centre = at(0.36, 0.12, 0.85);
            // A broken, low rosette beneath the trunk. Vary frond lengths
            // independently, so the ground cover has no straight polygon rim.
            let start = mesh.points.len();
            let sides = if self.close_detail { 16 } else { 8 };
            let frond = |i| {
                let key = pattern(ivec2(seed as i32, i));
                let angle = -std::f32::consts::TAU * i as f32 / sides as f32;
                let r = if i % 2 == 0 { 0.72 } else { 0.30 } + byte(key, 0) * 0.33;
                at(
                    0.36 + angle.cos() * r,
                    0.12 + angle.sin() * r * 0.76,
                    0.21 + byte(key, 1) * 0.42,
                )
            };
            let mut last = frond(0);
            for i in 1..=sides {
                let next = frond(i % sides);
                mesh.colored_tri(last, next, centre, [edge, moss, leaf]);
                last = next;
            }
            mesh.crown(start, centre.y - 0.85 / self.scale);
            mesh.root(start, centre.xz());
        });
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
                // Of the five distant pines in a stand, only its tallest
                // trees project above the surrounding canopy. Give the
                // outer boughs enough space to keep both lane types clear.
                let clearance = trees::MAX_RADIUS * self.scale / water::METRES;
                if !detail
                    && (byte(key, 2) < 0.55
                        || near_lane(self.map, pos, true, clearance)
                        || near_lane(self.map, pos, false, clearance))
                {
                    return;
                }
                let p = pos * u;
                if self.close_detail && (birch || byte(key, 0) < 0.68) {
                    self.brush(mesh, p, key, (1.9 + 2.8 * byte(key, 1)) * u);
                }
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
                if self.close_detail {
                    self.plant_tree(mesh, p, h, r, leaf, Species::Birch);
                    return;
                }
                let start = mesh.points.len();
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
                mesh.root(start, p);
                if detail {
                    mesh.tree(start, base.y);
                }
            },
        );
    }

    fn pine(&self, mesh: &mut Batch, p: Vec2, seed: u32, detail: bool) {
        let size = byte(seed, 2);
        let height = (13. + 20. * size) / self.scale;
        let spread = byte(seed, 1);
        let radius = (5.5 + 0.94 * size + 0.53 * spread) / self.scale;
        let ground = point(p, self.surface(p));
        let up = Vec3::Y * height;
        // Mature trees have a wide, sunlit shoulder above the skirt.
        // Leave more narrow spires among the exposed upland spruce.
        let stand = self.stand_tone(p);
        let spires = [0.56, 0.48, 0.42, 0.73, 0.63][self.id];
        let broad = spread + 0.16 * stand > spires;
        let tone = (0.32 + 0.36 * byte(seed, 3) + 0.61 * stand).clamp(0., 1.);
        let crown = self.foliage_tone(if broad {
            0.38 + 0.62 * tone
        } else {
            0.18 + 0.82 * tone
        });
        let crown = mix(crown, self.hillshade(p, ground.y, crown), 0.72);
        let tip = if self.id == 3 {
            mix(crown, 0xc1d1df, 0.52 + size * 0.19 + 0.20 * stand)
        } else {
            tint(crown, 1.12)
        };
        let skirt = 0.2 + 0.18 * spread;
        if !detail {
            let rim = mix(crown, tip, 0.2);
            let top = if self.id == 3 {
                mix(crown, tip, 0.59)
            } else {
                tip
            };
            mesh.treetop(ground, up, seed, rim, top);
            return;
        }
        if self.close_detail {
            let (model, width) = if broad {
                (Species::ScotsPine, (8.15 + size * 1.25) / self.scale)
            } else if byte(seed, 0) < 0.46 {
                (Species::Fir, radius)
            } else {
                (Species::Spruce, radius)
            };
            let evergreen = if broad {
                crown
            } else {
                mix(crown, 0x355c46, 0.26)
            };
            self.plant_tree(mesh, p, height, width, evergreen, model);
            return;
        }
        // Twelve triangles per tree. Sink the foot through the leaf litter.
        let start = mesh.points.len();
        mesh.taper(
            ground - Vec3::Y / self.scale,
            0.62 / self.scale,
            0.,
            height * 0.75,
            3,
            0x493630,
        );
        // Stagger the two tiers and vary the height of individual boughs.
        // The outer foliage shades into the lower skirt between tiers.
        let rotation = byte(seed, 0) * std::f32::consts::TAU;
        let (width, shoulder, cap) = if broad {
            let wide = (8.15 + size * 1.25) / self.scale;
            (wide, 0.67, wide * 0.91)
        } else {
            (radius, skirt + 0.32, radius * (0.64 + 0.26 * spread))
        };
        for (sides, level, width, peak, shade, light) in [
            (5, skirt, width, 0.88, tint(crown, 0.76), crown),
            (4, shoulder, cap, 1., crown, tip),
        ] {
            let edge = |i: i32| {
                let key = pattern(ivec2(seed as i32, sides + i));
                let angle = rotation + level - std::f32::consts::TAU * i as f32 / sides as f32;
                let ray = vec3(angle.cos(), 0., angle.sin());
                let height = level + (byte(key, 0) - 0.5) * 0.13;
                let point = ground + ray * width * (0.96 + byte(key, 1) * 0.04) + up * height;
                (
                    point,
                    ray * 0.6 + Vec3::Y * 0.8,
                    tint(shade, 0.86 + byte(key, 2) * 0.3),
                )
            };
            let first = edge(0);
            let mut a = first;
            for i in 1..=sides {
                let b = if i == sides { first } else { edge(i) };
                mesh.shaded_tri(
                    [a.0, b.0, ground + up * peak],
                    [a.2, b.2, light],
                    [a.1, b.1, Vec3::Y],
                );
                a = b;
            }
        }
        mesh.tree(start, ground.y);
        mesh.root(start, p);
    }
}

// Three front-facing triangles form a curved ribbon. Rolling the normals
// across its width softens the sunlit edge without adding another strip.
fn grass_blades(mesh: &mut Batch, base: Vec3, seed: u32, leaf: u32, straw: u32) {
    let u = water::METRES.recip();
    let start = mesh.points.len();
    let rotation = byte(seed, 3) * std::f32::consts::TAU;
    let length = 0.67 + 0.46 * byte(seed, 2);
    let root = tint(leaf, 0.58);
    for i in 0..5 + (seed % 3) as i32 {
        let h = pattern(ivec2(seed as i32, i + 113));
        let axis = Vec2::from_angle(rotation + 2.4 * i as f32 + 0.5 * byte(h, 0));
        let forward = point(axis, 0.);
        let side = point(axis.perp(), 0.);
        let foot = base + forward * (0.18 * byte(h, 1) * u);
        let height = length * (0.63 + 0.37 * byte(h, 2)) * u;
        let lean = forward * ((0.48 + 0.46 * byte(h, 1)) * u);
        let width = side * ((0.105 + 0.045 * byte(h, 3)) * u);
        let knee = foot + Vec3::Y * (0.61 * height) + 0.24 * lean;
        let tip = foot + Vec3::Y * height + lean;
        let shade = tint(leaf, 0.86 + 0.22 * byte(h, 3));
        let light = tint(mix(leaf, straw, byte(h, 0)), 1.16);
        let facing = Vec3::Y - forward * 0.46;
        let left = (facing - side * 0.33).normalize();
        let right = (facing + side * 0.33).normalize();
        let [a, b] = [foot - width, foot + width];
        let [c, d] = [knee - 0.66 * width, knee + 0.66 * width];
        // wind.wesl uses 12 + vertical distance above the pinned root.
        let bend = 12. + 0.61 * height;
        mesh.shaded_tri_alpha(
            [a, b, c],
            [root, root, shade],
            [left, right, left],
            [12., 12., bend],
        );
        mesh.shaded_tri_alpha(
            [c, b, d],
            [shade, root, shade],
            [left, right, right],
            [bend, 12., bend],
        );
        mesh.shaded_tri_alpha(
            [c, d, tip],
            [shade, shade, light],
            [left, right, Vec3::Y],
            [bend, bend, 12. + height],
        );
    }
    mesh.root(start, base.xz());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grass_tips(batch: Batch) -> Vec<bool> {
        use bevy::mesh::VertexAttributeValues;
        let mesh = batch.mesh();
        let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing scrub colours")
        };
        colours
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| tri[2][3] > 11. && tri[2][3] < 12.)
            .collect()
    }

    #[test]
    fn close_grass_curves_and_tapers_from_anchored_roots() {
        use bevy::mesh::VertexAttributeValues;
        let mut board = Board::new(0);
        board.close_detail = true;
        let mut batch = Batch::default();
        board.grass_clump(&mut batch, vec2(-43., -1.), 123);
        let (blades, tail) = batch.points.as_chunks::<9>();
        assert!(tail.is_empty() && blades.len() > 21);
        // At a 120 m view in an 816 px play area, subpixel bases turn
        // the swaying tips into disconnected sparks. Allow for the tilt.
        let pixel = 120. / 816.;
        for (i, blade) in blades.iter().enumerate() {
            let [left, right, knee_l, _, _, knee_r, _, _, tip] = blade.map(Vec3::from);
            let root = left.midpoint(right);
            let knee = knee_l.midpoint(knee_r);
            assert!(left.distance(right) * water::METRES * 0.8 >= pixel);
            assert!(knee_l.distance(knee_r) < left.distance(right));
            assert!(root.y < knee.y && knee.y < tip.y);
            assert!(root.xz().distance(knee.xz()) < knee.xz().distance(tip.xz()));
            assert!((tip.y - root.y) * water::METRES < 1.2);
            for [a, b, c] in blade.as_chunks::<3>().0 {
                let [a, b, c] = [*a, *b, *c].map(Vec3::from);
                assert!((b - a).cross(c - a).y > 0., "culled from above");
            }
            for (j, p) in blade.iter().enumerate() {
                let bend = batch.colors[i * 9 + j][3] - 12.;
                assert!((bend - (p[1] - root.y)).abs() < 1e-6);
            }
        }
        assert!(batch.normals.iter().all(|&n| Vec3::from(n).is_normalized()));
        assert_ne!(batch.normals[0], batch.normals[1]);
        assert_ne!(batch.normals[0], batch.normals[9]);

        // Every triangle of a blade must sample the same wheel contact.
        // A neighbouring tuft can remain upright under the hull.
        let mesh = batch.mesh();
        let Some(VertexAttributeValues::Float32x2(roots)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("missing grass roots")
        };
        let (anchors, tail) = roots.as_chunks::<9>();
        assert!(tail.is_empty());
        assert!(anchors.iter().all(|blade| *blade == [blade[0]; 9]));
        assert!(roots.iter().any(|&p| p != roots[0]));
    }

    #[test]
    fn sedge_rotates_by_tuft_and_keeps_its_silhouette_at_close_range() {
        let mut board = Board::new(0);
        let draw = |board: &Board, seed| {
            let mut batch = Batch::default();
            board.sedge(&mut batch, vec2(-43., -1.), seed);
            batch.points
        };
        let medium = draw(&board, 789);
        let direction = |v: &[[f32; 3]]| (Vec3::from(v[1]) - Vec3::from(v[0])).normalize();
        let other = draw(&board, 1567);
        assert!(direction(&medium).dot(direction(&other)).abs() < 0.99);
        board.close_detail = true;
        assert_eq!(medium, draw(&board, 789));
    }

    #[test]
    fn open_pasture_has_grass_without_solid_outcrops() {
        let board = Board::new(0);
        let tile = ivec2(-22, -1);
        let mut near = Batch::default();
        let mut far = Batch::default();
        board.scrub(&mut near, tile, true);
        board.scrub(&mut far, tile, false);
        assert!(far.points.is_empty());
        assert!(!near.points.is_empty());
        assert!(grass_tips(near).into_iter().all(|tip| tip));
    }

    #[test]
    fn close_terrain_breaks_up_repeating_scrub_groups() {
        let mut batch = Batch::default();
        // Bank stones separate the runs of wind-bent sedge tips.
        Board::new(0).scrub(&mut batch, ivec2(-8, -1), true);
        let lengths = grass_tips(batch)
            .split(|tip| !tip)
            .filter(|s| !s.is_empty())
            .map(<[_]>::len)
            .collect::<std::collections::HashSet<_>>();
        assert!(lengths.len() >= 4, "tuft sizes {lengths:?}");
    }

    #[test]
    fn wind_flexes_tree_crowns_and_grass_tips_but_pins_their_roots() {
        use bevy::mesh::VertexAttributeValues;
        let board = Board::new(0);
        let weights = |batch: Batch| {
            let mesh = batch.mesh();
            let Some(VertexAttributeValues::Float32x4(colours)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("missing plant colours");
            };
            colours
                .iter()
                .map(|c| {
                    if c[3] >= 11. {
                        -c[3].fract()
                    } else {
                        c[3] - 1.
                    }
                })
                .collect::<Vec<_>>()
        };
        let mut pine = Batch::default();
        board.pine(&mut pine, Vec2::ZERO, 123, true);
        let tree = weights(pine);
        assert_eq!(tree[0], 0.);
        assert!(tree[35] > tree[2] && tree[2] > 0.);
        let mut scrub = Batch::default();
        board.scrub(&mut scrub, ivec2(-22, -1), true);
        let grass = weights(scrub);
        assert!(grass.iter().any(|&w| w < 0.));
        for &[left, right, tip] in grass.as_chunks::<3>().0 {
            if tip < 0. {
                assert_eq!((left, right), (0., 0.));
            }
        }
        // Open grass between tufts takes light from the gust. Marking
        // pavement here would also make road paint appear to move.
        let mut terrain = Geometry::default();
        board.ground(&mut terrain);
        let ground = terrain.land.points.len();
        let bank = [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X]
            .map(|d| board.landform(vec2(-43., -1.) + d * 0.05));
        board.shore_quad(&mut terrain, bank);
        let end = terrain.land.points.len();
        board.roads(&mut terrain);
        let land = weights(terrain.land);
        assert!(land[..ground].iter().any(|&w| w < -1.));
        assert!(end > ground && land[ground..end].iter().all(|&w| w < -1.));
        assert!(land[end..].iter().all(|&w| w >= -1.));
    }

    #[test]
    fn dappled_forest_light_wraps_and_survives_at_sector_zoom() {
        for i in 0..64 {
            let p = vec2(0.13, i as f32 / 64.);
            assert!((foliage(p) - foliage(p + 1.)).abs() < 0.0001);
        }
        let texture = texture();
        let data = texture.data.unwrap();
        let offset = 4 * (512 * 512 + 256 * 256 + 128 * 128);
        // One texel now covers a 16 m patch. Compare sunlit crowns with
        // neighbouring pockets of shade at that distance.
        let mut samples = data[offset..offset + 64 * 64 * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|rgba| rgba[0])
            .collect::<Vec<_>>();
        samples.sort_unstable();
        let (low, high) = (samples[samples.len() / 10], samples[samples.len() * 9 / 10]);
        println!("Forest 16m albedo percentiles 10–90: {low}..{high}");
        assert!(high - low > 45, "sector contrast {low}..{high}");
    }

    #[test]
    fn crown_groups_retain_directional_relief_at_sector_and_map_scales() {
        for i in 0..64 {
            let p = vec2(0.17, i as f32 / 64.);
            for (v, w) in crown_sample(p).into_iter().zip(crown_sample(p + 1.)) {
                assert!(v.abs_diff(w) <= 1, "seam at {p}");
            }
        }
        let image = canopy_relief();
        let pixels = image.data.unwrap();
        // At roughly eight and four texels per group, adjacent slopes
        // should still face different directions after mip filtering.
        let mut offset = 0;
        for side in [512, 256, 128, 64] {
            let level = &pixels[offset..offset + side * side * 4];
            offset += level.len();
            if side > 256 {
                continue;
            }
            let texels = level.as_chunks::<4>().0;
            let relief = texels
                .iter()
                .map(|v| f32::from(v[0].abs_diff(v[1])))
                .sum::<f32>()
                / texels.len() as f32;
            assert!(relief > 22., "flat forest normals at {side}: {relief}");
            let delta = |d: usize| {
                texels
                    .iter()
                    .zip(&texels[d..])
                    .map(|(v, w)| f32::from(v[2].abs_diff(w[2])))
                    .sum::<f32>()
                    / (texels.len() - d) as f32
            };
            assert!(delta(2) > 17., "lost crown shading at {side}");
            if side == 256 {
                assert!(
                    delta(4) > delta(1) * 1.45,
                    "pixel noise dominates group contrast"
                );
            }
        }
    }

    #[test]
    fn forest_rim_thins_without_cutting_holes_in_the_interior() {
        use bevy::mesh::VertexAttributeValues;
        let board = Board::new(0);
        let mut mesh = Batch::default();
        let vertex = |point, cover| Canopy {
            point,
            cover,
            normal: Vec3::Y,
            shade: 0x325941,
        };
        Canopy::draw(
            &board,
            &mut mesh,
            [
                vertex(Vec3::ZERO, 1.),
                vertex(Vec3::Z, -1.),
                vertex(Vec3::X, -1.),
            ],
        );
        let mesh = mesh.mesh();
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing coverage");
        };
        assert_eq!(colors[0][3], 1.);
        assert_eq!(colors[1][3], 0.);
        assert_eq!(colors[2][3], 0.);
        for (i, p) in [(1, Vec2::Y * 0.5), (2, Vec2::X * 0.5)] {
            let ground = board.ground_shading(board.landform(p)).0;
            let linear =
                Color::srgb_u8((ground >> 16) as u8, (ground >> 8) as u8, ground as u8).to_linear();
            assert_eq!(&colors[i][..3], &[linear.red, linear.green, linear.blue]);
        }
        let texture = texture();
        let mut low = 255u8;
        let mut high = 0u8;
        for rgba in texture.data.unwrap().as_chunks::<4>().0 {
            low = low.min(rgba[3]);
            high = high.max(rgba[3]);
        }
        assert!(low as f32 / 255. > RIM_CUTOFF && high - low > 64);
    }

    #[test]
    fn distant_crowns_have_volume_around_the_surveyed_trunk() {
        let board = Board::new(0);
        let mut crown = Batch::default();
        board.pine(&mut crown, Vec2::ZERO, 0xffff_ffff, false);
        for axis in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            let extent = crown
                .points
                .iter()
                .map(|p| vec2(p[0], p[2]).dot(axis) * water::METRES)
                .fold(0., f32::max);
            assert!(extent > 5., "flat crown along {axis:?}, only {extent} m");
        }
    }

    #[test]
    fn distant_spruce_stay_visible_from_both_sides_of_the_sound() {
        let board = Board::new(3);
        let mut far = Batch::default();
        for i in 0..32 {
            board.pine(&mut far, Vec2::ZERO, pattern(ivec2(i, 3)), false);
        }
        for crown in far.points.as_chunks::<DISTANT_VERTICES>().0 {
            // Some faces of each tier naturally point away. Check that the
            // tree as a whole presents a broad, front-facing silhouette.
            for tier in [&crown[..12], &crown[12..]] {
                for eye in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
                    let view = Vec3::Y * 0.8 + eye * 0.6;
                    let visible = tier
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter(|face| {
                            let [a, b, c] = face.map(Vec3::from);
                            (b - a).cross(c - a).normalize().dot(view) > 0.2
                        })
                        .count();
                    assert!(visible >= 2, "narrow silhouette from {eye:?}");
                }
            }
        }
    }

    #[test]
    fn crowns_fill_out_the_stand_at_both_tree_levels() {
        use bevy::mesh::VertexAttributeValues;
        let b = Board::new(0);
        let mut near = Batch::default();
        let mut far = Batch::default();
        for i in 0..128 {
            let seed = pattern(ivec2(i, 3));
            b.pine(&mut near, Vec2::ZERO, seed, true);
            b.pine(&mut far, Vec2::ZERO, seed, false);
        }
        // Nearby crowns are individual boughs in atlas metres. Each distant
        // crown includes the lower neighbours in its projected footprint.
        for (tree, vertices, scale, range) in [
            (&near, 36, b.scale, 11.0..=14.0),
            (&far, DISTANT_VERTICES, water::METRES, 14.0..=19.0),
        ] {
            assert_eq!(tree.points.len(), 128 * vertices);
            let width = tree
                .points
                .chunks_exact(vertices)
                .map(|crown| {
                    let mut lo = 0.0f32;
                    let mut hi = 0.0f32;
                    for p in crown {
                        lo = lo.min(p[0]);
                        hi = hi.max(p[0]);
                    }
                    (hi - lo) * scale
                })
                .sum::<f32>()
                / 128.;
            println!(
                "Triangles per tree {}, mean crown width {width:.1}m",
                vertices / 3
            );
            assert!(range.contains(&width), "mean crown width {width:.1}m");
        }
        let mesh = far.mesh();
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing foliage colours");
        };
        for [left, right, tip] in colors.as_chunks::<3>().0 {
            assert!(tip[1] > left[1].max(right[1]), "need sunlit crowns");
        }
    }

    #[test]
    fn detailed_boughs_keep_the_surveyed_pine_top_and_footprint() {
        for id in 0..maps::COUNT {
            let mut board = Board::new(id);
            for i in 0..64 {
                let seed = pattern(ivec2(i, 3));
                let p = vec2(i as f32 / 10., -2.);
                let mut far = Batch::default();
                let mut close = Batch::default();
                board.pine(&mut far, p, seed, false);
                board.close_detail = true;
                board.pine(&mut close, p, seed, true);
                assert!(close.points.contains(&far.points[2]));
                assert!(close.points.len() / 3 <= 84);
                for &[x, y, z] in &close.points {
                    assert!(y <= far.points[2][1]);
                    assert!(vec2(x, z).distance(p) * board.scale < 10.);
                }
            }
        }
    }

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
            let n = far.points.len() / DISTANT_VERTICES;
            assert!(n > 50 && n <= 700, "{} trees on {}", n, b.map.name);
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
            assert!(far.colors.iter().all(|v| (10.0..10.1).contains(&v[3])));
            for crown in far.points.as_chunks::<DISTANT_VERTICES>().0 {
                let apex = Vec3::from(crown[2]);
                assert!(tips.contains(&crown[2].map(f32::to_bits)));
                let radius = crown
                    .iter()
                    .map(|p| vec2(p[0], p[2]).distance(apex.xz()) * water::METRES)
                    .fold(0., f32::max);
                let height = (apex.y - b.surface(apex.xz())) * b.scale;
                assert!((5.0..=trees::MAX_RADIUS).contains(&radius), "{radius} m");
                assert!((12.0..=34.0).contains(&height), "{height} m");
                let site = b.pos(apex.xz());
                assert!(b.map.cover(site) > 0. && b.map.shore(site) > 0.);
                assert!(!b.map.road(site));
                for local in [false, true] {
                    assert!(!near_lane(
                        b.map,
                        site.into(),
                        local,
                        radius * b.scale / water::METRES
                    ));
                }
            }
        }
    }

    #[test]
    fn heath_keeps_the_central_road_and_settlements_clear() {
        let board = Board::new(0);
        let mut near = Batch::default();
        let mut far = Batch::default();
        let tile = ivec2(-8, -1);
        board.scrub(&mut near, tile, true);
        board.scrub(&mut far, tile, false);
        assert!(!far.points.is_empty());
        assert!(far.points.len() < near.points.len());
        let mut close = near.points.iter();
        assert!(far.points.iter().all(|point| close.any(|p| p == point)));
        assert!(far.points.len() / 3 < 1300 && near.points.len() / 3 < 16_000);
        // The central road also crosses the southern edge of this meadow.
        let mut meadow = Batch::default();
        board.scrub(&mut meadow, ivec2(-22, -1), true);
        for &[x, h, z] in near.points.iter().chain(&far.points).chain(&meadow.points) {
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
fn rendered_trunks_stop_movement_but_a_single_tree_allows_sight() {
    let b = Board::new(0);
    let mut mesh = Batch::default();
    let tile = (Vec2::from(b.map.groves[0].pos) / (2. * b.scale))
        .floor()
        .as_ivec2();
    b.trees(&mut mesh, tile, false);
    assert!(mesh.points.len() > 90);
    let mut isolated = 0;
    let mut screened = 0;
    for crown in mesh.points.as_chunks::<DISTANT_VERTICES>().0 {
        let [x, _, z] = crown[2];
        let [x, z] = b.pos(vec2(x, z));
        assert!(!b.map.walkable([x, z]), "tree at {x} {z}");
        let (left, right) = ([x - 10., z], [x + 10., z]);
        assert!(!b.map.segment_open(left, right));
        let mut trees = 0;
        b.map.visit_trees(
            vec2(x - 15., z - 5.),
            vec2(x + 15., z + 5.),
            true,
            |_, _, _| trees += 1,
        );
        if trees == 1 {
            assert!(b.map.clear_sight(left, right), "isolated tree at {x} {z}");
            isolated += 1;
        }
        if !b.map.clear_sight([x - 120., z], [x + 120., z]) {
            screened += 1;
        }
    }
    assert!(isolated > 0 && screened > 0);
}

#[test]
fn neighbouring_stands_and_open_grass_have_distinct_local_tones() {
    let mut passed = 0;
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut forest = Vec::new();
        let mut open = Vec::new();
        let difference = |a: u32, b: u32| {
            [0, 8, 16]
                .map(|k| ((a >> k) as u8).abs_diff((b >> k) as u8) as f32)
                .into_iter()
                .sum::<f32>()
                / 3.
        };
        for z in -98..98 {
            for x in -98..98 {
                let key = ivec2(x, z) * 3;
                let p = key.as_vec2() / 6.;
                let cover = board.map.cover(board.pos(p));
                if cover > 0.7 {
                    let [a, b] = [key, key + ivec2(1, 2)].map(|i| board.canopy(i));
                    if a.cover > 0. && b.cover > 0. {
                        forest.push(difference(a.shade, b.shade));
                    }
                } else if cover < 0.01 && board.shore(p) > 1. {
                    let [a, b] =
                        [p, p + vec2(0.5, 0.)].map(|p| board.ground_shading(board.landform(p)).0);
                    open.push(difference(a, b));
                }
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        println!(
            "{}: canopy difference {:.1}, soil difference {:.1}",
            board.map.name,
            mean(&forest),
            mean(&open)
        );
        passed += usize::from(mean(&forest) > 8. && mean(&open) > 7.);
    }
    assert_eq!(passed, maps::COUNT);
}

#[test]
fn forest_floor_shading_is_continuous_across_triangle_edges() {
    let board = Board::new(0);
    let mut batch = Batch::default();
    board.woods(&mut batch);
    let mesh = batch.mesh();
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let mut seen = std::collections::HashMap::new();
    for (&p, &n) in points.iter().zip(normals) {
        if let Some(other) = seen.insert(p.map(f32::to_bits), Vec3::from(n)) {
            assert!(other.distance(n.into()) < 0.002, "lighting break at {p:?}");
        }
    }
}

#[test]
fn close_forest_has_low_ground_cover_under_the_trees() {
    let board = Board::new(0);
    let tile = ivec2(-20, -18);
    let mut mesh = Batch::default();
    board.undergrowth(&mut mesh, tile);
    assert!((900..6500).contains(&(mesh.points.len() / 3)));
    for [x, h, z] in mesh.points {
        let p = vec2(x, z);
        let cover = board.map.cover(board.pos(p));
        assert!(cover > maps::WOODLAND_THRESHOLD);
        assert!(!board.map.road(board.pos(p)));
        let height = (h - board.surface(p)) * board.scale;
        assert!((0.1..3.).contains(&height), "{height}");
    }
}

#[test]
fn mature_stands_mix_broad_and_narrow_crowns() {
    let b = Board::new(0);
    let mut near = Batch::default();
    for i in 0..128 {
        b.pine(&mut near, Vec2::ZERO, pattern(ivec2(i, 3)), true);
    }
    let mut broad = 0;
    for tree in near.points.as_chunks::<36>().0 {
        let spread = tree
            .iter()
            .map(|&p| Vec3::from(p).xz().length() * b.scale)
            .fold(0., f32::max);
        assert!(spread < 10., "overhanging a road");
        broad += usize::from(spread > 8.);
    }
    assert!(
        (32..96).contains(&broad),
        "{broad} spreading crowns in a stand of 128"
    );
}

#[test]
fn the_airport_hinterland_retains_clusters_of_low_vegetation_at_street_zoom() {
    let mut b = Board::new(maps::airfield::BOARD);
    let mut far = Batch::default();
    let mut near = Batch::default();
    let tile = ivec2(-19, 1);
    b.scrub(&mut far, tile, true);
    b.close_detail = true;
    b.scrub(&mut near, tile, true);
    assert!(near.points.len() > far.points.len() + 450);
    for [x, y, z] in near.points {
        let p = vec2(x, z);
        assert!((y - b.surface(p)) * water::METRES < 4.);
    }
}
