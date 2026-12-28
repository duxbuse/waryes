//! Small working sites beside the roads and waterfronts. Distances in the
//! layout plans are playable metres. All moving parts use the match clock.
use super::*;
use water::METRES;

mod crown;
mod fishery;
mod sound;

const U: f32 = 1. / METRES;
const IRON: u32 = 0x343e47;
const WOOD: u32 = 0x805741;
const LINEN: u32 = 0xe9d7ab;
const BRASS: u32 = 0xe2a945;
const RUBY: u32 = 0xb44435;

pub(super) struct Activity {
    origin: Vec3,
    kind: Movement,
}

enum Movement {
    Float,
    Standard,
    CupRotor,
    Sails,
    Shuttle(Vec3),
}

impl Activity {
    pub(super) fn pose(&self, seconds: f32) -> Transform {
        let phase = 1.73 * self.origin.x + 2.17 * self.origin.z;
        let pulse = seconds * 1.5 + phase;
        let mut pose = Transform::from_translation(self.origin);
        match self.kind {
            Movement::Float => {
                pose.translation.y += U * 0.65 * pulse.sin();
                pose.translation.x += U * 0.65 * (pulse * 0.53).cos();
                pose.rotation = Quat::from_rotation_z(0.024 * pulse.cos());
            }
            Movement::Standard => {
                let gust = (pulse * 2.8).sin() + (seconds * 2.1).cos();
                pose.rotation = Quat::from_rotation_y(0.28 + gust * 0.21)
                    * Quat::from_rotation_z(0.055 * (pulse * 3.1).sin());
                pose.scale.x = 0.96 + 0.04 * gust;
            }
            Movement::CupRotor => pose.rotation = Quat::from_rotation_y(2.8 * seconds + phase),
            Movement::Sails => pose.rotation = Quat::from_rotation_z(0.45 * seconds + phase),
            Movement::Shuttle(end) => {
                // End dwell for the loaders, then the tug backs out.
                let travel = self.origin.distance(end) * METRES / 8.;
                let half = travel + 1.5;
                let t = (seconds + phase).rem_euclid(2. * half);
                let s = ((half - (half - t).abs() - 0.75) / travel).clamp(0., 1.);
                pose.translation = self.origin.lerp(end, s);
            }
        }
        pose
    }
}

pub(super) fn moor(geo: &mut Geometry, mut hull: Batch, origin: Vec3) {
    for p in &mut hull.points {
        *p = (Vec3::from(*p) - origin).into();
    }
    moving(geo, hull, origin, Movement::Float);
}

fn moving(geo: &mut Geometry, mesh: Batch, origin: Vec3, kind: Movement) {
    geo.moving
        .push((mesh, Motion::Province(Activity { origin, kind })));
}

pub(super) fn winter_stop(p: Vec2) -> bool {
    sound::reserved(p)
}

pub(super) fn draw(board: &Board, geo: &mut Geometry) {
    let mut site = Site { board, geo };
    match board.id {
        0 => fishery::draw(&mut site),
        3 => sound::draw(&mut site),
        4 => crown::draw(&mut site),
        _ => (),
    }
}

struct Site<'a> {
    board: &'a Board,
    geo: &'a mut Geometry,
}
impl Site<'_> {
    fn clear(&self, p: Vec2, r: f32) -> bool {
        let q = p * (U * self.board.scale);
        let margin = r * (U * self.board.scale);
        let map = self.board.map;
        self.board.shore(p * U) > r * U
            && map.structure_at(q.into()).is_none()
            && !near_lane(map, q, true, margin)
            && !near_lane(map, q, false, margin)
            && !self
                .board
                .rail_intersects(Rect::from_center_size(q, Vec2::splat(margin * 2.)), 0.)
    }

    fn approach(&self, p: Vec2) -> Vec2 {
        roads::connection(self.board.map, p)
    }

    fn foot(&self, p: Vec2) -> Vec3 {
        point(p * U, self.board.surface(p * U))
    }

    fn strip(&mut self, a: Vec2, b: Vec2, width: f32, lift: f32, ink: u32) {
        let n = (b - a).normalize().perp() * width * 0.5;
        let base = self.geo.land.points.len();
        self.board.drape_surface(
            [a - n, a + n, b + n, b - n].map(|p| p * U),
            lift,
            |[a, b, c]| {
                self.geo.land.tri(a, b, c, ink);
            },
        );
        self.geo.land.paving(base, self.board.id);
    }

    fn pad(&mut self, p: Vec2, w: f32, d: f32, ink: u32) {
        let side = Vec2::X * w * 0.5;
        self.strip(p - side, p + side, d, 0.145, ink)
    }

    fn framed_pad(&mut self, p: Vec2, size: Vec2, border: f32, trim: u32, fill: u32) {
        let side = Vec2::X * size.x * 0.5;
        self.strip(p - side, p + side, size.y, 0.122, trim);
        self.pad(p, size.x - 2. * border, size.y - 2. * border, fill);
    }

    fn flag(&mut self, p: Vec2, h: f32, colour: u32) {
        let base = self.foot(p);
        let pole = base + Vec3::Y * h * U;
        self.geo.land.taper(
            base - Vec3::Y * U,
            0.66 * U,
            0.34 * U,
            (h + 2.) * U,
            6,
            IRON,
        );
        self.geo.land.taper(pole, 1.2 * U, 0., 2.8 * U, 6, BRASS);
        let mut flag = Batch::default();
        let l = h * 0.63;
        // A narrow gilded band runs under the forked tails.
        for i in 0..7 {
            let corner = |j: i32, y: f32| {
                let s = j as f32 / 7.;
                let notch = if j == 7 && y == 0.55 { 0.15 } else { 0. };
                l * U * vec3(s - notch, -0.47 * y - 0.07 * s, 0.105 * (s * 9.).sin())
            };
            for (a, b, c) in [(0., 0.38, colour), (0.38, 0.55, BRASS), (0.55, 1., colour)] {
                flag.quad(
                    corner(i, a),
                    corner(i + 1, a),
                    corner(i + 1, b),
                    corner(i, b),
                    c,
                );
            }
        }
        moving(self.geo, flag, pole, Movement::Standard);
    }

    // A low open-sided shelter with a folded roof and a row of timber bays.
    fn shed(&mut self, p: Vec2, len: f32, roof: u32) {
        let root = self.foot(p);
        let loc = |x, y, z| root + vec3(x, y, z) * U;
        let half = len * 0.5;
        let land = &mut self.geo.land;
        land.block(loc(0., -1.2, 0.), vec3(len, 3.8, 15.) * U, 0x756a5b);
        for i in -2..=2 {
            let x = (half - 0.8) * i as f32 * 0.5;
            for z in [-6., 6.] {
                land.block(loc(x, 3.5, z), vec3(1., 7.5, 1.) * U, WOOD)
            }
        }
        land.block(loc(0., 3., -6.), vec3(len, 6., 0.6) * U, WOOD);
        for s in [-1., 1.] {
            let e = half + 1.5;
            let edge = |side: f32| loc(side * e, 7., s * 8.7);
            let ridge = |side: f32| loc(side * e, 11., 0.);
            land.quad(
                edge(-s),
                edge(s),
                ridge(s),
                ridge(-s),
                if s < 0. { tint(roof, 0.85) } else { roof },
            );
            land.block(loc(0., 6.7, s * 8.4), vec3(len + 3., 0.65, 0.98) * U, LINEN);
        }
        land.block(loc(0., 10.9, 0.), vec3(len + 3., 0.65, 0.95) * U, IRON);
        self.geo
            .fire
            .block(loc(0., 6., 6.3), vec3(1.8, 0.8, 0.9) * U, 0xffbb63);
    }

    fn van(&mut self, from: Vec2, to: Vec2, colour: u32) {
        let mut vehicle = Batch::default();
        let mut part = |x, y, z, w, h, d, c| vehicle.block(vec3(x, y, z) * U, vec3(w, h, d) * U, c);
        part(0., 1.25, 0., 13., 1.2, 4.4, IRON);
        part(4.6, 2.4, 0., 3.5, 2., 4.3, colour);
        part(4.6, 3.7, 0., 3.4, 1.2, 4., 0x263f48);
        part(4.6, 4.5, 0., 3.7, 0.53, 4.4, LINEN);
        part(-2., 3.2, 0., 8.3, 3.3, 4.4, colour);
        part(-2., 4.86, 0., 7.9, 0.24, 3.9, LINEN);
        for x in [-4.7, 1.4, 4.9] {
            for z in [-2.18, 2.18] {
                part(x, 0.87, z, 1.75, 1.75, 0.55, 0x222426);
            }
        }
        let base = self.foot(from) + Vec3::Y * 0.085 * U;
        let end = self.foot(to) + Vec3::Y * 0.085 * U;
        moving(self.geo, vehicle, base, Movement::Shuttle(end));
    }
}

impl Site<'_> {
    // Earth and road slush keep their own pigments. The paving finish
    // would frost the tracks white and erase them at command zoom.
    fn earth(&mut self, corners: [Vec2; 4], lift: f32, ink: u32) {
        self.board
            .drape_surface(corners.map(|p| p * U), lift, |[a, b, c]| {
                self.geo.land.tri(a, b, c, ink);
            });
    }

    fn grove_tree(&mut self, p: Vec2, h: f32, slender: bool) {
        // These trees stay resident when detail tiles unload. Use the same
        // leaf masks, snow and wind anchors as their roadside neighbours.
        let seed = woods::pattern(p.round().as_ivec2());
        let (species, shade) = match (self.board.id, slender) {
            (3, _) if woods::byte(seed, 2) < 0.42 => (Species::Fir, 0x365559),
            (3, _) => (Species::Spruce, 0x294852),
            (_, true) => (Species::Poplar, 0x354d32),
            (0, _) => (Species::Birch, 0x617d4a),
            _ => (Species::Oak, 0x67844a),
        };
        let radius = h * if slender { 0.23 } else { 0.42 };
        let leaf = tint(shade, 0.84 + 0.36 * woods::byte(seed, 1));
        self.board
            .plant_tree(&mut self.geo.land, p * U, h * U, radius * U, leaf, species);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permanent_groves_use_leaf_clusters_and_tiered_conifers() {
        for (id, slender) in [(0, false), (3, true), (4, false), (4, true)] {
            let board = Board::new(id);
            let mut geo = Geometry::default();
            let p = vec2(-6380., -4780.);
            let mut site = Site {
                board: &board,
                geo: &mut geo,
            };
            site.grove_tree(p, 20., slender);
            let mut tips = Vec::new();
            for (&v, c) in geo.land.points.iter().zip(&geo.land.colors) {
                let radius = Vec3::from(v).xz().distance(p * U) * METRES;
                assert!(radius <= if slender { 4.61 } else { 8.41 });
                if c[3] >= 3. && !tips.contains(&v) {
                    tips.push(v);
                }
            }
            assert!(tips.len() >= 3, "flat crown on map {id}");
        }
    }

    #[test]
    fn range_light_at_western_fish_landing() {
        let board = Board::new(0);
        let mut geo = Geometry::default();
        draw(&board, &mut geo);
        let at = vec2(-1495., 5510.) * U;
        assert!(board.shore(at) < 0.);
        assert!(
            geo.fire
                .points
                .iter()
                .any(|&p| Vec3::from(p).xz().distance(at) * METRES < 6.)
        );
    }

    #[test]
    fn local_motion_has_no_frame_history() {
        for id in [0, 3, 4] {
            let mut geo = Geometry::default();
            draw(&Board::new(id), &mut geo);
            assert!(!geo.moving.is_empty());
            for (mesh, motion) in geo.moving {
                assert!(!mesh.points.is_empty());
                if let Motion::Province(effect) = motion {
                    let start = effect.pose(7.);
                    assert_ne!(effect.pose(11.), start);
                    assert_eq!(start, effect.pose(7.));
                }
            }
        }
    }
}
