//! Civil freight traffic. Work inside the painted equipment limits
//! so there is no scenery between a taxiing convoy and its next turn.
use super::*;

#[test]
fn ramp_traffic_leaves_flight_lines_and_helipads_clear() {
    use maps::airfield::{RUNWAY, TAXI_WIDTH, WIDTH, taxiways};
    let mut mesh = Batch::default();
    draw(&mut mesh);
    for x in [-700., 430., 1240.] {
        assert!(
            mesh.points.iter().any(|&v| {
                let p = Vec3::from(v) * METRES;
                (p.x - x).abs() < 35. && p.y > 9. && (p.z - 1490.).abs() < 45.
            }),
            "missing tail at stand {x}"
        );
    }
    for &v in &mesh.points {
        let pos = Vec3::from(v) * METRES;
        let p = pos.xz();
        assert!((0.0..18.).contains(&pos.y), "equipment height at {pos}");
        assert!(p.distance(vec2(p.x.signum() * 133., 1526.)) > 50.);
        assert!((p.y - RUNWAY).abs() > WIDTH * 0.5 + 10.);
        for [a, b] in taxiways() {
            let [a, b] = [a, b].map(Vec2::from);
            let t = (p - a).dot(b - a) / a.distance_squared(b);
            assert!(
                p.distance(a.lerp(b, t.clamp(0., 1.))) > TAXI_WIDTH * 0.5 + 7.,
                "equipment in lane at {p}"
            );
        }
    }
}

const IVORY: u32 = 0xece9d9;
const RED: u32 = 0xca392b;
const GLASS: u32 = 0x264251;
const TYRE: u32 = 0x262929;
const AMBER: u32 = 0xf1ac35;
const ORANGE: u32 = 0xf06c25;

pub(super) fn draw(batch: &mut Batch) {
    // The two large freight stands face the sheds. The shorter east
    // commuter has already turned out for the next departure.
    for (x, z, facing, scale) in [
        (-700., 1492., 1., 1.),
        (430., 1480., -1., 0.81),
        (1240., 1498., 1., 0.92),
    ] {
        Ramp {
            batch,
            origin: vec3(x, 0.1, z),
            facing,
            scale,
        }
        .freighter();
    }
    for (x, z, facing, carts) in [
        (-1305., 1480., -1., 3),
        (-751., 1470., 1., 3),
        (-320., 1483., 1., 2),
        (205., 1523., -1., 3),
        (477., 1515., -1., 2),
        (910., 1462., 1., 3),
        (1184., 1512., -1., 3),
    ] {
        Ramp {
            batch,
            origin: vec3(x, 0.1, z),
            facing,
            scale: 1.,
        }
        .tug(carts);
    }
    Ramp {
        batch,
        origin: vec3(-1240., 0.1, 1492.),
        facing: 1.,
        scale: 1.,
    }
    .heavy_maintenance();
    service_yards(batch);
    for x in [-1670., 1670.] {
        Ramp {
            batch,
            origin: vec3(x, 0.1, 1870.),
            facing: 1.,
            scale: 1.,
        }
        .windsock();
    }
}

struct Ramp<'a> {
    batch: &'a mut Batch,
    origin: Vec3,
    facing: f32,
    scale: f32,
}

impl Ramp<'_> {
    fn at(&self, p: Vec3) -> Vec3 {
        (self.origin + p * vec3(self.facing, 1., self.facing) * self.scale) / METRES
    }

    fn block(&mut self, p: Vec3, size: Vec3, ink: u32) {
        self.batch
            .block(self.at(p), size * (self.scale / METRES), ink);
    }

    fn panel(&mut self, points: [Vec3; 4], ink: u32) {
        let [a, b, c, d] = points.map(|p| self.at(p));
        self.batch.quad(a, b, c, d, ink);
    }

    // Elliptical cross sections from nose to tail. The middle pair of
    // sections doubles as the window belt and the red postal stripe.
    fn shell(&mut self, x: f32, rings: &[(f32, f32, f32)], cabin: bool) {
        for (i, &[a, b]) in rings.array_windows().enumerate() {
            let at = |n: usize, (z, y, r): (f32, f32, f32)| {
                let (sin, cos) = (n as f32 * std::f32::consts::TAU / 12.).sin_cos();
                vec3(x + r * cos, y + r * sin, z)
            };
            for k in 0..12 {
                let ink = match (cabin, i, k) {
                    (true, 1, 0..=5) => GLASS,
                    (true, 2..=4, 0 | 5) | (false, 0, _) => RED,
                    (false, 1, _) => TYRE,
                    (_, _, 7..=10) => 0x99a2a4,
                    _ => IVORY,
                };
                self.panel([at(k, a), at(k + 1, a), at(k + 1, b), at(k, b)], ink);
            }
        }
        for (z, y, r) in [rings[0], rings[rings.len() - 1]] {
            self.block(vec3(x, y, z), vec3(1.6 * r, 1.6 * r, 0.2), TYRE);
        }
    }

    fn freighter(&mut self) {
        self.shell(
            0.,
            &[
                (-24., 4.3, 0.5),
                (-21., 4.7, 2.4),
                (-17., 5.3, 3.4),
                (6., 5.3, 3.4),
                (13., 5.8, 2.7),
                (21., 7., 1.2),
                (24., 7.3, 0.35),
            ],
            true,
        );
        // High wings with tapered outer panels and a narrow red tip.
        for s in [-1., 1.] {
            for (span, leading, chord, height) in [(30., -7., 10., 7.9), (12., 16., 6., 8.)] {
                let edge = |u: f32, v: f32| {
                    vec3(
                        s * span * u,
                        height + u,
                        leading + chord * (u * 0.39 + v * (1. - 0.5 * u)),
                    )
                };
                // Trailing flaps and a pair of narrow bands just inboard
                // of the red tip remain legible from the overhead camera.
                for (lo, hi, front, back, ink) in [
                    (0.16, 0.8, 0.8, 0.99, 0xb2b9b3),
                    (0.69, 0.73, 0., 0.8, RED),
                    (0.76, 0.79, 0., 0.8, RED),
                ] {
                    let mut band = [
                        edge(lo, front),
                        edge(lo, back),
                        edge(hi, back),
                        edge(hi, front),
                    ];
                    if s < 0. {
                        band.reverse();
                    }
                    self.panel(band.map(|p| p + Vec3::Y * 0.035), ink);
                }
                for (lo, hi, ink) in [(0., 0.84, IVORY), (0.84, 1., RED)] {
                    let mut top = [edge(lo, 0.), edge(lo, 1.), edge(hi, 1.), edge(hi, 0.)];
                    if s < 0. {
                        top.reverse();
                    }
                    let h = Vec3::Y * 0.8;
                    self.panel(top, ink);
                    let mut under = top.map(|p| p - h);
                    under.reverse();
                    self.panel(under, 0x818b8d);
                    for j in 0..4 {
                        let (a, b) = (top[j], top[(j + 1) % 4]);
                        self.panel([b, a, a - h, b - h], if j == 1 { ink } else { 0xb3b8ae });
                    }
                }
            }
            // Twin nacelles, parked four-bladed propellers and yellow tips.
            let x = s * 10.;
            self.shell(
                x,
                &[
                    (-11., 6., 1.1),
                    (-10., 6., 1.9),
                    (-9., 6., 1.9),
                    (-1., 6., 1.65),
                    (4., 6., 0.6),
                ],
                false,
            );
            let hub = vec3(x, 6., -11.5);
            self.block(hub, Vec3::splat(1.5), RED);
            for n in 0..4 {
                let angle = 0.58 * s + n as f32 * std::f32::consts::FRAC_PI_2;
                let d = vec3(angle.cos(), angle.sin(), 0.);
                let w = vec3(-d.y, d.x, 0.) * 0.45;
                for (a, b, ink) in [(0.5, 4.3, TYRE), (4.3, 5., AMBER)] {
                    let blade = [
                        hub + d * a - w,
                        hub + d * a + w,
                        hub + d * b + w,
                        hub + d * b - w,
                    ];
                    self.panel(blade, ink);
                    let [a, b, c, d] = blade;
                    self.panel([d, c, b, a], ink);
                }
            }
            let mut fin = [
                vec3(s * 0.7, 7., 13.),
                vec3(s * 0.7, 7., 23.),
                vec3(s * 0.46, 16., 23.),
                vec3(s * 0.46, 16., 19.),
            ];
            if s > 0. {
                fin.reverse();
            }
            self.panel(fin, RED);
            // Bright tail pennant and the raised cargo hatch.
            self.block(vec3(s * 0.58, 13., 20.4), vec3(0.15, 1.1, 4.9), IVORY);
            self.block(vec3(s * 3.25, 3.6, 3.), vec3(2.8, 1.9, 5.2), 0xb9b6aa);
            self.block(vec3(s * 3.33, 5.6, -11.), vec3(0.23, 2.4, 5.8), 0xd5d6ca);
            self.block(vec3(s * 3.48, 5.8, -11.), vec3(0.15, 0.55, 4.8), RED);
        }
        self.panel(
            [
                vec3(-0.46, 16., 19.),
                vec3(-0.46, 16., 23.),
                vec3(0.46, 16., 23.),
                vec3(0.46, 16., 19.),
            ],
            RED,
        );
        for (base, cap) in [(13., 19.), (23., 23.)] {
            let mut seam = [
                vec3(-0.7, 7., base),
                vec3(-0.46, 16., cap),
                vec3(0.46, 16., cap),
                vec3(0.7, 7., base),
            ];
            if base == 23. {
                seam.reverse();
            }
            self.panel(seam, RED);
        }
        // Gear, wheel chocks and fluorescent safety cones.
        for (x, z) in [(-4.2, 3.), (4.2, 3.), (0., -16.)] {
            self.block(vec3(x, 1., z), vec3(1.6, 2., 2.1), TYRE);
            self.block(vec3(x, 2.7, z), vec3(0.8, 2.4, 0.7), 0x818686);
            for s in [-1., 1.] {
                self.block(vec3(x, 0.35, z + s * 1.45), vec3(2., 0.7, 0.8), AMBER);
            }
        }
        for x in [-34., 34.] {
            for z in [-10., 10.] {
                self.block(vec3(x, 0.18, z), vec3(2., 0.36, 2.), TYRE);
                self.block(vec3(x, 0.97, z), vec3(1.22, 1.26, 1.22), ORANGE);
                self.block(vec3(x, 1.9, z), vec3(0.8, 0.6, 0.8), IVORY);
            }
        }
    }

    // A four-engine hauler on the west stand, with the forward hatch
    // against a mobile service dock. Leave the tug outside the wingtip.
    fn heavy_maintenance(&mut self) {
        self.shell(
            0.,
            &[
                (-45., 6.3, 0.45),
                (-41., 7., 3.6),
                (-35., 7.7, 5.6),
                (14., 7.7, 5.6),
                (27., 9., 3.8),
                (38., 10.3, 1.9),
                (43., 10.8, 0.4),
            ],
            true,
        );
        let teal = 0x26737d;
        for s in [-1., 1.] {
            // Swept main planes and high tailplane, with an inspection
            // stripe and contrasting tips on both leading edges.
            for (span, root, sweep, chord, height) in
                [(50., -13., 22., 21., 10.), (17., 29., 9., 10., 13.)]
            {
                let edge = |t: f32, back: f32| {
                    vec3(
                        s * span * t,
                        height + 1.4 * t,
                        root + sweep * t + back * chord * (1. - 0.67 * t),
                    )
                };
                for (a, b, ink) in [(0., 0.72, IVORY), (0.72, 0.78, AMBER), (0.78, 1., teal)] {
                    let mut top = [edge(a, 0.), edge(a, 1.), edge(b, 1.), edge(b, 0.)];
                    if s < 0. {
                        top.reverse();
                    }
                    self.panel(top, ink);
                    let drop = Vec3::Y * 1.3;
                    for i in 0..4 {
                        let l = top[i];
                        let r = top[(i + 1) % 4];
                        self.panel([r, l, l - drop, r - drop], 0x929a98);
                    }
                    let mut underside = top.map(|v| v - drop);
                    underside.reverse();
                    self.panel(underside, 0x737e84);
                }
            }
            for (x, z) in [(17., -12.), (32., -5.)] {
                self.block(vec3(x * s, 8., z + 7.), vec3(2., 4., 6.), 0x636866);
                self.shell(
                    x * s,
                    &[
                        (z, 5.3, 2.4),
                        (z + 0.9, 5.3, 2.95),
                        (z + 2., 5.3, 2.95),
                        (z + 10., 5.3, 2.7),
                        (z + 14., 5.3, 1.65),
                    ],
                    false,
                );
            }
            let mut fin = [
                vec3(s * 0.86, 10., 24.),
                vec3(s * 0.86, 10., 42.),
                vec3(s * 0.42, 17.5, 43.),
                vec3(s * 0.42, 17.5, 36.),
            ];
            if s > 0. {
                fin.reverse();
            }
            self.panel(fin, teal);
            self.block(vec3(s * 6., 2., 6.), vec3(3., 4., 8.), TYRE);
            self.block(vec3(s * 6., 5., 6.), vec3(1.4, 5., 5.), 0x7e8284);
            for z in [-10., 6., 22.] {
                self.block(vec3(s * 56., 0.55, z), vec3(1.8, 1.1, 4.), ORANGE);
            }
        }
        self.panel(
            [
                vec3(-0.42, 17.5, 36.),
                vec3(-0.42, 17.5, 43.),
                vec3(0.42, 17.5, 43.),
                vec3(0.42, 17.5, 36.),
            ],
            teal,
        );
        self.block(vec3(0., 1.45, -31.), vec3(2., 2.9, 3.), TYRE);
        // Safety rails flank the lift and the open aircraft door.
        self.block(vec3(-5.52, 8.2, -28.), vec3(0.3, 4.5, 6.8), GLASS);
        self.block(vec3(-15., 6.4, -28.), vec3(19., 1.4, 10.), AMBER);
        for z in [-32., -24.] {
            self.block(vec3(-15., 9., z), vec3(19., 0.7, 0.7), ORANGE);
            for x in [-23., -15., -7.] {
                self.block(vec3(x, 5.1, z), vec3(0.9, 8., 0.9), AMBER);
                self.block(vec3(x, 1., z), vec3(1.6, 2., 2.4), TYRE);
            }
        }
        for i in 0..7 {
            self.block(
                vec3(-25. - i as f32 * 1.4, 6.45 - i as f32 * 0.95, -28.),
                vec3(1.5, 1., 7.),
                0x8b9290,
            );
        }
    }

    fn tug(&mut self, carts: i32) {
        // Painted parking corners keep the train clear of the tow path.
        for side in [-1., 1.] {
            for (z, dir) in [(-6., 1.), (carts as f32 * 10. + 6., -1.)] {
                self.block(
                    vec3(side * 4.5, 0.022, z + dir * 3.),
                    vec3(0.7, 0.04, 6.),
                    IVORY,
                );
                self.block(vec3(side * 2.6, 0.022, z), vec3(3.1, 0.04, 0.7), AMBER);
            }
        }
        // Linked luggage dollies. The last one is waiting to be loaded.
        for i in 0..=carts {
            let p = |y, z| vec3(0., y, i as f32 * 10. + z);
            for x in [-2., 2.] {
                for z in [-2.4, 2.4] {
                    self.block(p(0.87, z) + Vec3::X * x, vec3(1., 1.74, 1.9), TYRE);
                }
            }
            self.block(
                p(1.68, 0.),
                vec3(4.5, 1.2, 7.8),
                if i == 0 { AMBER } else { 0x728082 },
            );
            if i == 0 {
                self.block(p(3.4, 0.8), vec3(4., 2.4, 4.), GLASS);
                self.block(p(4.8, 0.8), vec3(4.4, 0.5, 4.6), AMBER);
                self.block(p(5.4, 0.8), Vec3::splat(0.85), ORANGE);
            } else {
                self.block(p(1., -5.), vec3(0.6, 0.6, 2.7), TYRE);
                if i < carts {
                    self.block(
                        p(3.6, 0.),
                        vec3(4., 2.7, 7.),
                        if i == 1 { 0xb48a5d } else { 0x8c5850 },
                    );
                    for z in [-2., 2.] {
                        self.block(p(3.65, z), vec3(4.1, 2.8, 0.4), 0x55483c);
                    }
                }
            }
        }
    }

    fn windsock(&mut self) {
        self.block(vec3(0., 0.25, 0.), vec3(6., 0.5, 6.), 0x837d69);
        self.block(vec3(0., 7., 0.), vec3(0.68, 14., 0.68), IVORY);
    }
}

// Stand furniture distinguishes the three services without scattering props
// across the apron. Keep the two tow circuits open along the rear of the stands.
fn service_yards(batch: &mut Batch) {
    let mut ramp = Ramp {
        batch,
        origin: Vec3::ZERO,
        facing: 1.,
        scale: 1.,
    };
    // A mobile gantry lifts a bank of replacement engines outside the overhaul works.
    for (x, z) in [(-975., 1466.), (987., 1447.)] {
        ramp.origin = vec3(x, 0.1, z);
        for side in [-1., 1.] {
            for i in [-1., 1.] {
                let dx = side * 32.;
                ramp.block(vec3(dx, 1.3, 12. * i), vec3(4., 2.6, 5.), TYRE);
                ramp.block(vec3(dx, 8., 11. * i), vec3(2.5, 12., 2.5), ORANGE);
            }
            ramp.block(vec3(0., 14., 11. * side), vec3(68., 3., 3.), AMBER);
            ramp.block(vec3(side * 32., 14., 0.), vec3(2.6, 3., 28.), ORANGE);
        }
        for i in -1..=1 {
            let dx = i as f32 * 19.;
            ramp.block(vec3(dx, 1., 3.), vec3(12., 2., 21.), 0x445e63);
            // Turbines on skids, with a recessed dark intake.
            for j in 0..10 {
                let jet = |n: i32, z: f32, r: f32| {
                    let (s, c) = (n as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    vec3(dx + c * r, 6.6 + s * r, z)
                };
                for (z, d, r, w, ink) in [
                    (-6., 9., 4.7, 4.7, IVORY),
                    (9., 11., 4.7, 4.8, RED),
                    (11., 11., 4.8, 3.8, 0xabab9a),
                    (11., 9., 3.8, 0., TYRE),
                ] {
                    ramp.panel(
                        [
                            jet(j, z, r),
                            jet(j + 1, z, r),
                            jet(j + 1, d, w),
                            jet(j, d, w),
                        ],
                        ink,
                    );
                }
            }
        }
        ramp.block(vec3(-14., 15.9, 0.), vec3(5., 2.3, 28.), 0x357577);
        ramp.block(vec3(-14., 11., 0.), vec3(0.7, 8., 0.7), TYRE);
        ramp.block(vec3(-14., 7., 0.), vec3(5., 2., 2.), AMBER);
    }
    // Tanker staging near the dispersal bays with emergency red tenders
    // along the eastern edge. Keep the marked lanes free down the middle.
    for (x, z, fire) in [
        (-1280., 2153., false),
        (-1256., 2153., false),
        (-934., 2171., false),
        (1032., 2158., true),
        (1171., 2162., true),
        (1190., 2162., true),
    ] {
        ramp.origin = vec3(x, 0.1, z);
        let colour = if fire { RED } else { AMBER };
        for side in [-1., 1.] {
            for axle in [-8., 5., 9.] {
                ramp.block(vec3(side * 2.8, 1.2, axle), vec3(1.4, 2.4, 2.6), TYRE);
            }
        }
        ramp.block(vec3(0., 2., 0.), vec3(6., 1.55, 24.), TYRE);
        ramp.block(vec3(0., 3.75, -8.6), vec3(6.6, 3.5, 7.), colour);
        ramp.block(vec3(0., 4.9, -9.5), vec3(6.7, 1.6, 5.7), GLASS);
        ramp.block(vec3(0., 6., -8.6), vec3(6.9, 0.8, 7.), colour);
        ramp.block(vec3(0., 6.7, -8.6), vec3(4.2, 0.81, 1.2), ORANGE);
        if fire {
            ramp.block(vec3(0., 4.7, 4.), vec3(6.8, 4.65, 15.5), RED);
            ramp.block(vec3(0., 4.5, 4.), vec3(7., 1.1, 15.7), IVORY);
            for dx in [-1.6, 1.6] {
                ramp.block(vec3(dx, 7.5, 4.), vec3(0.48, 0.82, 18.), 0xb5b8bb);
            }
            for i in -2..=4 {
                ramp.block(
                    vec3(0., 7.4, 2. + i as f32 * 2.3),
                    vec3(3.1, 0.54, 0.5),
                    IVORY,
                );
            }
        } else {
            ramp.block(vec3(0., 4.6, 4.), vec3(6.65, 3.98, 16.), IVORY);
            ramp.block(vec3(0., 6.8, 4.), vec3(5.15, 1.7, 16.), IVORY);
            for dz in [-1., 9.] {
                ramp.block(vec3(0., 5.1, dz), vec3(6.81, 5.31, 1.1), colour);
            }
        }
    }
    // Transit canopies and short wheelbase airport buses. The terminal
    // forecourt has a sheltered path to baggage claim and two waiting bays.
    ramp.origin = vec3(279., 0.1, 1422.);
    for j in -3..=3 {
        let z = j as f32 * 10.;
        for x in [-7., 7.] {
            ramp.block(vec3(x, 3.6, z), vec3(0.65, 7.2, 0.65), TYRE);
        }
        ramp.block(
            vec3(0., 7.6, z),
            vec3(21., 1.1, 9.9),
            if j % 2 == 0 { IVORY } else { 0x487d84 },
        );
        ramp.block(vec3(-5., 1.2, z), vec3(1.9, 1.9, 6.), 0xa57450);
    }
    for (x, z, ink) in [
        (258., 1407., 0x327981),
        (258., 1440., 0x327981),
        (-284., 1380., RED),
        (-284., 1420., RED),
    ] {
        ramp.origin = vec3(x, 0.1, z);
        for a in [-3., 3.] {
            for b in [-6., 6.] {
                ramp.block(vec3(a, 1., b), vec3(1., 2., 2.7), TYRE);
            }
        }
        ramp.block(vec3(0., 2.2, 0.), vec3(6.6, 2., 21.), ink);
        ramp.block(vec3(0., 4., 0.), vec3(6.5, 2., 20.8), GLASS);
        ramp.block(vec3(0., 5.25, 0.), vec3(6.9, 0.6, 21.1), IVORY);
        for z in [-7., -2., 3., 8.] {
            ramp.block(vec3(0., 4., z), vec3(6.7, 2., 0.45), IVORY);
        }
    }
    // Freight runs on the outside stands. Alternate loaded and vacant lanes.
    for (x, z, n) in [
        (-1337., 1453., 3),
        (-1162., 1484., 2),
        (-550., 1440., 2),
        (734., 1452., 4),
        (824., 1442., 3),
        (1302., 1472., 3),
        (613., 1447., 2),
    ] {
        for row in 0..n {
            for col in 0..3 {
                let key = woods::pattern(ivec2(x as i32 + col, row));
                if key.is_multiple_of(5) {
                    continue;
                }
                ramp.origin = vec3(x + col as f32 * 10., 0.1, z + row as f32 * 19.);
                let h = if key % 3 == 1 { 4. } else { 8. };
                let ink = [0xad5535, 0x547576, 0xb0844d, 0x814a45, 0x697489][key as usize % 5];
                ramp.block(vec3(0., h * 0.5, 0.), vec3(8., h, 16.), ink);
                for d in [-5., 5.] {
                    ramp.block(vec3(0., h * 0.5, d), vec3(8.1, h + 0.12, 0.65), 0xbfb29a);
                }
            }
        }
    }
}

#[test]
fn repair_gantry_and_passenger_shelters_have_distinct_stands() {
    let mut batch = Batch::default();
    draw(&mut batch);
    for (x, z, h) in [(-978., 1466., 14.), (288., 1422., 6.), (750., 1490., 6.)] {
        assert!(
            batch.points.iter().any(|&v| {
                let p = Vec3::from(v) * METRES;
                p.xz().distance(vec2(x, z)) < 45. && p.y > h
            }),
            "no equipment at {x}, {z}"
        );
    }
}

#[test]
fn west_cargo_stand_has_a_wide_jet_and_a_docking_platform() {
    let mut mesh = Batch::default();
    draw(&mut mesh);
    let mut wings = [false; 2];
    let mut dock = false;
    for &v in &mesh.points {
        let p = Vec3::from(v) * METRES - vec3(-1240., 0., 1492.);
        if p.x.abs() > 100. || p.z.abs() > 58. {
            continue;
        }
        if p.x.abs() > 43. && p.y > 9. && p.z.abs() < 23. {
            wings[usize::from(p.x > 0.)] = true;
        }
        dock |= p.x < -12. && p.x > -28. && p.z < -18. && p.y > 8.;
    }
    assert_eq!(wings, [true; 2]);
    assert!(dock);
}
