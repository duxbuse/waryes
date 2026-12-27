//! Visitor facilities in the protected woodland. Trail and cabin offsets
//! are in metres, so even the Crown's high-country refuges stay human-sized.
use super::*;

const TIMBER: u32 = 0x764c3d;
const COPPER: u32 = 0x41726d;
const POST: u32 = 0x403539;
const LAMP: u32 = 0xffbc76;

fn local(p: [i16; 2]) -> Vec2 {
    Vec2::from(p.map(f32::from))
}

impl Board {
    pub(super) fn park_shade(&self, p: Vec2, shade: u32) -> u32 {
        let Some(site) = self.map.park_at(self.pos(p)) else {
            return shade;
        };
        let [ridge, forest, heath] = [
            [0x305c59, 0x274934, 0x635839],
            [0x3a5040, 0x344531, 0x466653],
            [0x6f523a, 0x725035, 0x964e2e],
            [0x778c9b, 0x49646b, 0x81827d],
            [0x395449, 0x465736, 0x827146],
        ][self.id];
        let canopy = if site.is_national() {
            ridge
        } else if site.is_forest() {
            forest
        } else {
            heath
        };
        mix(shade, canopy, 0.35)
    }

    pub(super) fn parks(&self, geo: &mut Geometry) {
        let u = self.scale.recip();
        for park in self.map.parks {
            let centre = Vec2::from(park.centre(self.scale)) * u;
            let at = |x, z| centre + vec2(x, z) * u;
            let base = |p| point(p, self.surface(p));
            let roof = if self.id == 3 {
                0xa2aeb6
            } else if park.is_forest() {
                0x965b46
            } else {
                COPPER
            };
            // A low, irregular patch of open grass swept clear around the lodge.
            let apron = [
                (-74, 6),
                (-58, -32),
                (-6, -44),
                (51, -34),
                (66, -2),
                (57, 26),
                (18, 46),
                (-37, 39),
            ];
            let start = geo.land.points.len();
            for (a, b) in apron.iter().zip(apron.iter().cycle().skip(1)) {
                let p = at(a.0 as f32, a.1 as f32);
                let q = at(b.0 as f32, b.1 as f32);
                self.drape(
                    &mut geo.land,
                    [p, p.lerp(q, 0.5), q, centre],
                    0.23,
                    if self.id == 3 { 0x879599 } else { 0x676245 },
                );
            }

            geo.land.pasture(start);

            // A softer worn verge follows each trail. It carries the route
            // at sector zoom, where the footpath itself is subpixel.
            let [verge, gravel] = [
                [0x84734b, 0xc8ad7b],
                [0x87633e, 0xd0a677],
                [0x936543, 0xdba974],
                [0x65727b, 0xd0d6d6],
                [0x827040, 0xd2b378],
            ][self.id];
            let footpath = |mesh: &mut Batch, a: Vec2, b: Vec2, width: f32, lift, colour| {
                let run = (b - a).normalize() * u * width * 0.5;
                let n = run.perp();
                self.drape(
                    mesh,
                    [a - n - run, a + n - run, b + n + run, b - n + run],
                    lift,
                    colour,
                );
            };
            for &edge in maps::trail(park).array_windows::<2>() {
                let [p, q] = edge.map(|o| centre + local(o) * u);
                let width = if park.is_national() { 4.2 } else { 2.7 };
                footpath(&mut geo.land, p, q, width + 8., 0.30, verge);
                footpath(&mut geo.land, p, q, width, 0.42, gravel);
            }
            for (a, b) in [
                ((-38., -3.), (0., 0.)),
                ((0., 0.), (32., 4.)),
                ((32., 4.), (32., -14.)),
                ((32., 4.), (43., 18.)),
                ((0., 15.), (-26., 24.)),
            ] {
                footpath(&mut geo.land, at(a.0, a.1), at(b.0, b.1), 3.6, 0.42, gravel);
            }
            let height = if park.is_national() {
                36.
            } else if park.is_forest() {
                26.
            } else {
                14.
            };
            if !self.draw_ruin(&mut geo.land, at(-38., -3.)) {
                self.lookout(geo, at(-38., -3.), height, roof);
            }
            if !self.draw_ruin(&mut geo.land, at(32., -14.)) {
                self.lodge(geo, at(32., -14.), roof);
            }

            // Painted trail board, wooden benches and sheltered fire circle.
            for k in [-1., 1.] {
                let p = at(k * 2. + 10., 16.);
                geo.land
                    .block(base(p) + Vec3::Y * u, vec3(0.3, 5., 0.3) * u, POST);
                let p = at(43., 18. + k * 2.);
                geo.land
                    .block(base(p) + Vec3::Y * 0.17 * u, vec3(6., 1.4, 0.7) * u, TIMBER);
            }
            geo.land.block(
                base(at(10., 16.)) + Vec3::Y * 2.4 * u,
                vec3(4.1, 2.2, 0.5) * u,
                COPPER,
            );
            geo.land.block(
                base(at(10., 16.)) + Vec3::Y * 3.6 * u,
                vec3(5.3, 0.37, 1.9) * u,
                TIMBER,
            );
            geo.land.block(
                base(at(43., 18.)) + Vec3::Y * 0.65 * u,
                vec3(6.5, 1.2, 2.1) * u,
                TIMBER,
            );
            for n in 0..12 {
                let q = at(-26., 24.)
                    + Vec2::from_angle(n as f32 * std::f32::consts::TAU / 12.) * 3.4 * u;
                geo.land.taper(
                    base(q) - Vec3::Y * 0.45 * u,
                    1.18 * u,
                    0.65 * u,
                    1.4 * u,
                    5,
                    self.paint.cliff,
                );
            }
            // Wild birch away from the path, with lighter crowns among the pines.
            for (i, (x, z)) in maps::TRAIL_TREES.into_iter().enumerate() {
                let p = base(at(x, z));
                let h = (10. + (i * 3 % 7) as f32) * u;
                let paint = if self.id == 3 {
                    0x7e918c
                } else if self.id == 2 {
                    0xa86536
                } else {
                    0x78824d
                };
                self.plant_tree(&mut geo.land, p.xz(), h, h * 0.32, paint, Species::Birch);
            }
        }
    }

    fn lodge(&self, g: &mut Geometry, p: Vec2, roof: u32) {
        let u = self.scale.recip();
        let corners = [(-13., -7.), (-13., 7.), (13., 7.), (13., -7.)]
            .map(|(x, z)| self.surface(p + vec2(x, z) * u));
        let high = corners.into_iter().fold(self.surface(p), f32::max);
        let low = corners.into_iter().fold(self.surface(p), f32::min) - 2. * u;
        let at = |x, y, z| point(p, high) + vec3(x, y, z) * u;
        let h = (high - low) * self.scale;
        g.land
            .block(at(0., -h * 0.5, 0.), vec3(26., h, 14.) * u, 0x665851);
        g.land.block(at(0., 3., 0.), vec3(25., 6., 13.) * u, TIMBER);
        for sign in [-1., 1.] {
            g.land.quad(
                at(-14. * sign, 6., 8. * sign),
                at(14. * sign, 6., 8. * sign),
                at(14. * sign, 11., 0.),
                at(-14. * sign, 11., 0.),
                roof,
            );
            let end = sign * 12.5;
            g.land.tri(
                at(end, 6., sign * 6.5),
                at(end, 6., -sign * 6.5),
                at(end, 11., 0.),
                POST,
            );
            for slit in [4., 8.5] {
                g.fire
                    .block(at(sign * slit, 3., 6.55), vec3(2., 1.35, 0.12) * u, LAMP);
            }
        }
        g.land.block(at(-8., 9., -1.), vec3(2., 9., 2.) * u, POST);
        g.land
            .block(at(0., 2.1, 6.6), vec3(2.8, 4.2, 0.25) * u, POST);
        g.land
            .block(at(0., 0., 8.6), vec3(10., 0.9, 3.8) * u, TIMBER);
        for side in [-1., 1.] {
            g.land
                .block(at(4.6 * side, -h * 0.5, 10.), vec3(0.5, h, 0.5) * u, POST);
        }
    }

    // The lookout platform is level, with each leg following the slope.
    fn lookout(&self, g: &mut Geometry, p: Vec2, h: f32, roof: u32) {
        let u = self.scale.recip();
        let at = |x, y, z| point(p, self.surface(p)) + vec3(x, y, z) * u;
        for (x, z) in [(5., 5.), (5., -5.), (-5., 5.), (-5., -5.)] {
            let ground = (self.surface(p + vec2(x, z) * u) - self.surface(p)) * self.scale - 1.;
            g.land.block(
                at(x, (h + ground) * 0.5, z),
                vec3(1.3, h - ground, 1.3) * u,
                POST,
            );
        }
        for level in [h * 0.36, h * 0.70, h] {
            g.land
                .block(at(0., level, 0.), vec3(11., 0.7, 11.) * u, TIMBER);
        }
        g.land
            .block(at(0., h, 0.), vec3(16., 1., 16.) * u, 0x8d6950);
        g.land
            .block(at(0., h + 3., 0.), vec3(11., 6., 11.) * u, POST);
        for side in [-1., 1.] {
            g.land.block(
                at(side * 7.9, h + 1.35, 0.),
                vec3(0.3, 1.9, 16.) * u,
                TIMBER,
            );
            g.land.block(
                at(0., h + 1.35, side * 7.9),
                vec3(16., 1.9, 0.3) * u,
                TIMBER,
            );
            for i in -2..=2 {
                g.fire.block(
                    at(i as f32 * 2., h + 4., side * 5.54),
                    vec3(1.5, 2., 0.16) * u,
                    LAMP,
                );
                g.fire.block(
                    at(side * 5.54, h + 4., i as f32 * 2.),
                    vec3(0.16, 2., 1.5) * u,
                    LAMP,
                );
            }
        }
        let corners = [(7., 7.), (7., -7.), (-7., -7.), (-7., 7.)].map(|(x, z)| at(x, h + 6., z));
        for i in 0..4 {
            g.land
                .tri(corners[i], corners[(i + 1) % 4], at(0., h + 11., 0.), roof);
        }
        g.land
            .block(at(0., h + 12., 0.), vec3(0.46, 8., 0.46) * u, POST);
        g.fire
            .block(at(0., h + 16., 0.), vec3(0.72, 0.72, 0.72) * u, 0xff4330);
    }
}

#[test]
fn reserves_have_visitor_facilities() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        let mut geo = Geometry::default();
        board.parks(&mut geo);
        assert!(!geo.land.points.is_empty());
        assert!(geo.land.points.len() < 30_000);
        for &[x, y, z] in &geo.land.points {
            let p = board.pos(vec2(x, z));
            assert!(y.is_finite() && board.map.park_at(p).is_some());
            assert!(board.map.ground(p) && board.map.shore(p) > 0. && !board.map.paved(p));
        }
        for site in board.map.parks {
            let c = site.centre(board.scale);
            assert!(board.map.park_clearing(c) && board.map.walkable(c));
            assert!(!board.map.walkable([c[0] + 32., c[1] - 14.]));
            for (x, z) in maps::TRAIL_TREES {
                assert!(!board.map.walkable([c[0] + x, c[1] + z]));
            }
            assert!(geo.fire.points.iter().any(|&[x, y, z]| {
                let p = vec2(x, z);
                (board.surface(p) - y).abs() * board.scale > 22.
                    && Vec2::from(c).distance(p * board.scale) < 80.
            }));
        }
    }
}
