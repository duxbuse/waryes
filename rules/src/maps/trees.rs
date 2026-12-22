//! Each tree is planted once in world space, independent of camera tiles or
//! render quality. Streaming and ground navigation use the same trunk positions.
use super::*;
use glam::{IVec2, Vec2, ivec2, vec2};

// Footpaths loop back to a shared trailhead. Small spurs lead to the
// observation tower west of the path and the visitor lodge to the east.
const RIDGE: &[[i16; 2]] = &[
    [0, 0],
    [6, -54],
    [-48, -126],
    [-196, -177],
    [-388, -141],
    [-584, -236],
    [-779, -514],
    [-658, -694],
    [-347, -799],
    [-94, -718],
    [76, -792],
    [357, -544],
    [314, -406],
    [477, -275],
    [228, -115],
    [193, 47],
    [153, 128],
    [64, 146],
    [5, 89],
    [0, 0],
];
const FOREST: &[[i16; 2]] = &[
    [0, 0],
    [2, -81],
    [-55, -149],
    [-147, -208],
    [-312, -178],
    [-554, -70],
    [-619, 189],
    [-527, 321],
    [-437, 292],
    [-187, 351],
    [-127, 295],
    [-116, 144],
    [-7, 79],
    [0, 0],
];
const HEATH: &[[i16; 2]] = &[
    [0, 0],
    [0, -70],
    [-112, -214],
    [-89, -361],
    [158, -407],
    [223, -302],
    [428, -360],
    [489, -98],
    [685, 15],
    [517, 231],
    [369, 315],
    [162, 273],
    [77, 153],
    [9, 90],
    [0, 0],
];
pub fn trail(park: &Park) -> &'static [[i16; 2]] {
    if park.is_national() {
        RIDGE
    } else if park.is_forest() {
        FOREST
    } else {
        HEATH
    }
}
fn local(p: [i16; 2]) -> Vec2 {
    Vec2::from(p.map(f32::from))
}

// Local offsets in metres. Turn and stretch the same brush at each stand.
// The gaps between boughs and neighbouring trees survive close inspection.
const STAND: [(f32, f32); 12] = [
    (-57., 4.),
    (-42., -14.),
    (-39., 27.),
    (-26., 6.),
    (-13., -14.),
    (-7., 11.),
    (3., 30.),
    (12., -7.),
    (20., -30.),
    (26., 12.),
    (41., 1.),
    (56., -21.),
];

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

// Vary the tree line once when baking the map. Mirrored atlas stands share
// the same pattern relative to their approach, including on scaled maps.
impl Grove {
    pub(super) fn cover(&self, p: Point) -> f32 {
        let centre = Vec2::from(self.pos);
        let axes = Vec2::from(self.radii);
        let delta = (Vec2::from(p) - centre) / axes;
        let radius = delta.length_squared();
        if radius >= 1.85 {
            return 0.;
        }
        if radius <= 0.18 {
            return 1.;
        }
        let local = delta * centre.signum();
        let origin = centre.abs() / axes;
        let noise = |at: Vec2| {
            let grid = at.floor();
            let cell = grid.as_ivec2();
            let [x, z] = (at - grid).to_array().map(smooth);
            let row = |j| {
                let left = byte(pattern(cell + ivec2(0, j)), 1);
                let right = byte(pattern(cell + ivec2(1, j)), 1);
                left + x * (right - left)
            };
            (row(0) * (1. - z) + row(1) * z) * 2. - 1.
        };
        // Long fingers of trees with smaller inlets and open meadows
        // between them. Keep the dense centre and soften the outer fringe.
        let ridge = 2. * local.x * local.y / radius;
        let stands = noise(origin * 7. + local * 2.7);
        let gaps = noise(origin * 23. + local * 6.6);
        let reach = 0.26 * ridge + 0.43 * stands + 0.22 * gaps;
        let edge = 1. + smooth((radius - 0.18) / 0.42) * reach.clamp(-0.64, 0.8);
        smooth((edge - radius) * 2.)
    }
}

impl Map {
    pub fn park_clearing(&self, pos: Point) -> bool {
        self.parks.iter().any(|site| {
            let p = Vec2::from(pos) - Vec2::from(site.centre(self.size / 100.));
            if p.abs().max_element() > 850. {
                return false;
            }
            if (p / vec2(80., 62.)).length_squared() < 1. {
                return true;
            }
            trail(site).array_windows::<2>().any(|&edge| {
                let [a, b] = edge.map(local);
                let v = b - a;
                let nearest = a + v * ((p - a).dot(v) / v.length_squared()).clamp(0., 1.);
                nearest.distance_squared(p) < 9. * 9.
            })
        })
    }
}

impl Map {
    fn trees_clear_of_roads(&self, p: Vec2) -> bool {
        self.secondary_distance(p.into()) > self.size * 0.00354 + 16.
            || !self
                .secondary_roads
                .iter()
                .any(|&e| offset(p.into(), e) <= 15.5)
    }

    pub(super) fn plant(&self, mut emit: impl FnMut(Vec2, u32, bool, bool)) {
        let scale = self.size / 100.;
        // Cull empty stands before testing individual trees. Cover is a
        // bilinear patch, so its maximum is on a corner of the coarse cell.
        for j in 0..SIDE - 1 {
            for i in 0..SIDE - 1 {
                let k = j * SIDE + i;
                if [k, k + 1, k + SIDE, k + SIDE + 1]
                    .iter()
                    .all(|&id| self.samples[id].cover <= 0.05)
                {
                    continue;
                }
                let low = ivec2(i as i32 - 100, j as i32 - 100);
                for y in -1..=4 {
                    for x in -1..=4 {
                        let cell = low * 4 + ivec2(x, y);
                        let seed = pattern(cell);
                        let center =
                            (cell.as_vec2() + vec2(byte(seed, 0), byte(seed, 1))) * (scale / 8.);
                        let angle = Vec2::from_angle(byte(seed, 2) * std::f32::consts::TAU);
                        let spread = 0.78 + byte(seed, 3) * 0.87;
                        let lo = low.as_vec2() * (scale * 0.5);
                        let hi = lo + scale * 0.5;
                        let margin = Vec2::splat(112.);
                        let rail = self.railway().intersects(center, margin, 9.);
                        let lane = self.water_lane_intersects(center, margin);
                        let court = self.reservoirs.iter().any(|lake| {
                            (center - Vec2::from(lake.dam(scale))).abs().max_element() < 480.
                        });
                        for (n, &(dx, dz)) in STAND.iter().enumerate() {
                            let key = pattern(ivec2(seed as i32, n as i32 + 1));
                            let p = center
                                + angle.rotate(
                                    vec2(dx, dz) * spread + vec2(byte(key, 0), byte(key, 1)) * 6.,
                                );
                            if p.cmplt(lo).any() || p.cmpge(hi).any() {
                                continue;
                            }
                            let pos = p.into();
                            if self.cover(pos) <= 0.05 + 0.62 * byte(key, 0)
                                || self.road(pos)
                                || self.shore(pos) < 16.
                                || self.buildings.iter().any(|site| {
                                    (p - Vec2::from(site.pos))
                                        .abs()
                                        .cmplt(Vec2::from(site.clearing()) * 0.5 + 14.)
                                        .all()
                                })
                                || !self.trees_clear_of_roads(p)
                                || self.park_clearing(pos)
                                || (court
                                    && self.reservoirs.iter().any(|lake| {
                                        let local = (p - Vec2::from(lake.dam(scale))).abs();
                                        local.y < 225.
                                            && local.x < if lake.metropolitan { 330. } else { 215. }
                                    }))
                                || (lane && self.water_lane_intersects(p, Vec2::ZERO))
                                || (rail && self.railway().intersects(p, Vec2::ZERO, 9.))
                            {
                                continue;
                            }
                            emit(p, key, matches!(n, 0 | 2 | 5 | 8 | 10), false);
                        }
                    }
                }
            }
        }
        for park in self.parks {
            let centre = Vec2::from(park.centre(scale));
            let step = if park.is_forest() {
                12.
            } else if park.is_national() {
                14.
            } else {
                20.
            };
            let n = (920_f32 / step).ceil() as i32;
            for j in -n..n {
                for i in -n..n {
                    let cell = ivec2(i, j);
                    let key = pattern(cell + centre.as_ivec2());
                    let delta = (cell.as_vec2() + vec2(byte(key, 0), byte(key, 1)) * 0.87) * step;
                    let p = centre + delta;
                    if byte(key, 3) <= ((920. - delta.length()) / 465.).min(0.81)
                        && !self.park_clearing(p.into())
                    {
                        emit(p, key, false, key % 5 >= 2 && self.index != Some(3));
                    }
                }
            }
        }
    }
}

pub const TRAIL_TREES: [(f32, f32); 13] = [
    (-57., 4.),
    (-51., 15.),
    (-63., -9.),
    (-33., -27.),
    (-44., -23.),
    (14., -33.),
    (30., -36.),
    (55., 8.),
    (58., -5.),
    (41., 30.),
    (23., 29.),
    (-15., 39.),
    (-24., -25.),
];
impl Map {
    pub fn visit_bank_trees(&self, lake: &Reservoir, mut emit: impl FnMut(Vec2, f32, usize)) {
        let scale = self.size / 100.;
        let u = scale.recip();
        let centre = Vec2::from(lake.centre(scale));
        let dam = Vec2::from(lake.dam(scale));
        let clear = if lake.metropolitan { 360. } else { 245. };
        let n = if lake.metropolitan { 115 } else { 72 };
        for i in 0..n {
            if (i * 7) % 17 < 6 {
                continue;
            }
            let ray = Vec2::from_angle(i as f32 * std::f32::consts::TAU / n as f32);
            let mut lo = 0.;
            let mut hi = 2.5 * scale;
            for _ in 0..11 {
                let r = (lo + hi) * 0.5;
                if lake.contains((centre + ray * r).into(), scale) {
                    lo = r;
                } else {
                    hi = r;
                }
            }
            let bank = centre + ray * hi;
            for j in 0..3 {
                let p = bank
                    + ray * (15. + ((i * 11 + j * 13) % 26) as f32)
                    + ray.perp() * ((j - 1) as f32 * 14.);
                let margin = self.shore(p.into());
                if !(7.0..50.).contains(&margin)
                    || p.distance(dam) < clear
                    || self.roads.iter().any(|&e| offset(p.into(), e) <= 29.)
                    || self
                        .secondary_roads
                        .iter()
                        .any(|&e| offset(p.into(), e) <= 23.5)
                    || self.water_lane_intersects(p, Vec2::splat(5.))
                    || self.railway().intersects(p, Vec2::splat(7.5), 0.)
                {
                    continue;
                }
                let q = p * u;
                // The rendered shoreline is clipped on terrain triangles.
                // Skip a tree if it would stand seaward of a diagonal edge.
                let a = (q * 2.).floor() * 0.5;
                let f = (q - a) * 2.;
                let other = a + if f.x > f.y { Vec2::X } else { Vec2::Y } * 0.5;
                let shore = self.shore((a * scale).into()) * (1. - f.max_element())
                    + self.shore(((a + 0.5) * scale).into()) * f.min_element()
                    + self.shore((other * scale).into()) * (f.x - f.y).abs();
                if shore < 6. {
                    continue;
                }
                let h = 6. + ((i * 13 + j * 3) % 9) as f32;
                emit(p, h, (i + j) as usize % 2);
            }
        }
    }
}
