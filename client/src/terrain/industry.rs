//! Small working equipment tied to the freight clock. All dimensions and
//! paths here are in playable metres, including local vehicle meshes.
use super::*;
use std::f32::consts::{PI, TAU};
use water::METRES;

pub(super) const PUMPS: [(f32, f32); 3] = [(-1032., 1451.), (-916., 1448.), (934., 1484.)];

const STEEL: u32 = 0x485563;
const IRON: u32 = 0x313338;
const AMBER: u32 = 0xe29b31;
const PALE: u32 = 0xe9dfc6;
const OXIDE: u32 = 0xa54b32;
const ENAMEL: u32 = 0x407678;

#[derive(Clone, Copy)]
pub(super) enum Machine {
    Sock { pole: Vec3 },
    Tractor { lane: Circuit, lag: f32 },
    Conveyor { from: Vec3, to: Vec3, phase: f32 },
    Powder { source: Vec3, phase: f32 },
    Trolley { origin: Vec3 },
}

#[derive(Clone, Copy)]
pub(super) struct Circuit {
    centre: Vec2,
    half: f32,
    radius: f32,
    speed: f32,
}

impl Circuit {
    // Two straight legs joined by semicircles. The trailers follow the
    // same curve with a fixed hitch spacing instead of swinging into stands.
    fn at(self, distance: f32) -> (Vec2, Vec2) {
        let leg = self.half * 2. + self.radius * PI;
        let t = distance.rem_euclid(leg * 2.);
        let offset = t % leg - self.half;
        let sign = if t < leg { 1. } else { -1. };
        let (p, dir) = if offset < self.half {
            (vec2(offset, -self.radius), Vec2::X)
        } else {
            let axis = Vec2::from_angle((offset - self.half) / self.radius);
            (Vec2::X * self.half - axis.perp() * self.radius, axis)
        };
        (self.centre + p * sign, dir * sign)
    }
}

const LANES: [Circuit; 3] = [
    Circuit {
        centre: Vec2::new(-950., 1530.),
        half: 203.,
        radius: 15.,
        speed: 13.,
    },
    Circuit {
        centre: Vec2::new(704., 1534.),
        half: 174.,
        radius: 12.,
        speed: 11.,
    },
    Circuit {
        centre: Vec2::new(313., 1501.),
        half: 55.,
        radius: 18.,
        speed: 8.,
    },
];

impl Machine {
    pub(super) fn pose(&self, seconds: f32) -> Transform {
        let mut rotation = Quat::IDENTITY;
        let mut size = Vec3::ONE;
        let pos = match *self {
            Self::Sock { pole } => {
                let gust = (1.6 * seconds + pole.x * 0.0012).sin();
                rotation = Quat::from_rotation_y(0.27 * (seconds * 0.74).sin() + 0.09 * gust)
                    * Quat::from_rotation_z(0.11 * gust + 0.085 * (3.7 * seconds).sin());
                pole
            }
            Self::Tractor { lane, lag } => {
                let (p, d) = lane.at(seconds * lane.speed - lag + lane.centre.x * 0.88);
                rotation = Quat::from_rotation_y(-d.to_angle());
                point(p, 0.18)
            }
            Self::Conveyor { from, to, phase } => {
                let t = (phase + seconds * 6.5 / from.distance(to)).fract();
                let p = from.lerp(to, t);
                size = Vec3::splat(blend(t * 24.).min(blend((1. - t) * 30.)).max(0.001));
                rotation = Quat::from_rotation_arc(Vec3::X, (to - from).normalize());
                p
            }
            Self::Powder { source, phase } => {
                let t = (phase + seconds / 5.2).fract();
                let drift = vec3(26., 29., 9. + 8. * phase);
                size = vec3(1., 0.72, 0.81) * (t * PI).sin().max(0.001) * (0.5 + t);
                rotation = Quat::from_rotation_y(phase * TAU + t);
                source + drift * t
            }
            Self::Trolley { origin } => origin + Vec3::X * 86. * (seconds * 0.12).sin(),
        };
        Transform::from_translation(pos / METRES)
            .with_rotation(rotation)
            .with_scale(size / METRES)
    }
}

pub(super) fn draw(board: &Board, geo: &mut Geometry) {
    match board.id {
        maps::airfield::BOARD => {
            airport(geo);
            service_islands(geo);
            glass_racks(board, &mut geo.land);
            board.west_bank_trees(&mut geo.land);
            board.outlying_equipment(geo);
            square(board, geo);
            shipyard(board, geo);
        }
        2 => {
            quarries(board, geo);
            pit_edges(board, geo);
            mill_pipes(board, &mut geo.land);
        }
        _ => (),
    }
}

fn ground(board: &Board, p: Vec2) -> Vec3 {
    point(p, board.surface(p / METRES) * METRES)
}

fn block(batch: &mut Batch, p: Vec3, size: Vec3, ink: u32) {
    batch.block(p / METRES, size / METRES, ink);
}

pub(super) fn beam(batch: &mut Batch, a: Vec3, b: Vec3, width: f32, height: f32, ink: u32) {
    let direction = (b - a).normalize();
    let cross = direction.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let side = cross * width * 0.5;
    let up = cross.cross(direction) * height * 0.5;
    let from = [-side - up, side - up, side + up, -side + up].map(|v| (a + v) / METRES);
    let to = from.map(|v| v + (b - a) / METRES);
    for i in 0..4 {
        let j = (i + 1) % 4;
        batch.quad(from[i], to[i], to[j], from[j], ink);
    }
    let [p, q, r, s] = from;
    batch.quad(p, q, r, s, ink);
    let [p, q, r, s] = to;
    batch.quad(s, r, q, p, ink);
}

// Repair trestles and a hose reel at the engine shop, with two marked refuel
// islands between stands. Their delineators stay inside the equipment line.
fn service_islands(geo: &mut Geometry) {
    let land = &mut geo.land;
    for (x, z) in PUMPS {
        let root = vec3(x, 0., z);
        for side in [-1., 1.] {
            block(
                land,
                root + vec3(side * 5., 0.94, 0.),
                vec3(0.94, 1.8, 23.),
                0xcbb58f,
            );
            for end in [-1., 1.] {
                block(
                    land,
                    root + vec3(side * 4., 2.12, end * 9.7),
                    vec3(1., 4., 1.),
                    AMBER,
                );
                block(
                    land,
                    root + vec3(side * 4., 2.6, end * 9.7),
                    vec3(1.2, 0.81, 1.2),
                    IRON,
                );
            }
        }
        block(land, root + Vec3::Y * 0.58, vec3(9.5, 1., 23.), 0x7c7770);
        for i in [-1., 1.] {
            let pump = root + Vec3::Z * i * 5.;
            block(land, pump + Vec3::Y * 3., vec3(4., 4., 5.), OXIDE);
            block(land, pump + Vec3::Y * 5., vec3(4.1, 2., 5.2), PALE);
            block(land, pump + Vec3::Y * 5., vec3(4.3, 0.98, 3.6), IRON);
            block(land, pump + Vec3::Y * 6.2, vec3(4.5, 0.56, 5.42), OXIDE);
            for side in [-1., 1.] {
                let bend = pump + vec3(side * 3.6, 1.65, 0.);
                beam(
                    land,
                    pump + vec3(side * 2., 5.45, -1.9),
                    bend,
                    0.42,
                    0.42,
                    IRON,
                );
                beam(
                    land,
                    pump + vec3(side * 2., 4.12, 1.9),
                    bend,
                    0.42,
                    0.42,
                    IRON,
                );
            }
        }
    }
    // Open servicing bays have a mixed line of tool chests and racks.
    for (x, z) in [
        (-1028., 1490.),
        (-910., 1482.),
        (1018., 1498.),
        (-388., 1456.),
        (503., 1443.),
    ] {
        for i in 0..3 {
            let base = vec3(x, 0., z + i as f32 * 7.);
            block(land, base + Vec3::Y * 0.87, vec3(7., 1.5, 4.6), IRON);
            block(
                land,
                base + Vec3::Y * 2.8,
                vec3(6.7, 3., 4.4),
                if i == 0 { ENAMEL } else { OXIDE },
            );
            for off in [-2.4, 2.4] {
                block(land, base + vec3(off, 2.44, 0.), vec3(0.62, 4., 4.6), PALE);
            }
        }
    }
    // Banks of apron lights frame each entrance, leaving the tow lane free.
    for (x, z) in [
        (-1346., 1437.),
        (-1105., 1432.),
        (-848., 1431.),
        (-562., 1414.),
        (-315., 1422.),
        (232., 1415.),
        (568., 1414.),
        (844., 1410.),
        (1095., 1416.),
        (1348., 1441.),
        (905., 2173.),
        (-906., 2163.),
        (1291., 2177.),
        (-1291., 2188.),
    ] {
        let at = vec3(x, 0., z);
        block(land, at + Vec3::Y * 1.1, vec3(5., 2., 5.), IRON);
        block(land, at + Vec3::Y * 13., vec3(1.1, 25., 1.1), STEEL);
        for h in [3., 7., 11.] {
            block(land, at + Vec3::Y * h, vec3(1.3, 1.8, 1.3), AMBER);
        }
        block(land, at + Vec3::Y * 25., vec3(13., 3.6, 2.), STEEL);
        for d in [-4., 0., 4.] {
            block(
                &mut geo.fire,
                at + vec3(d, 25., if z < 2000. { 1.02 } else { -1.02 }),
                vec3(2.94, 2.6, 0.63),
                0x7b9eab,
            );
        }
    }
    // Red and white obstacle panels at the airfield entrances, with lit caps.
    for sign in [-1., 1.] {
        for z in [1313., 1489., 1652., 1788., 1920., 2080., 2295.] {
            let origin = vec3(sign * 2157., 0., z);
            for i in -3..=3 {
                block(
                    land,
                    origin + vec3(0., 1.6, i as f32 * 6.),
                    vec3(3., 3., 6.),
                    if i % 2 == 0 { OXIDE } else { PALE },
                );
            }
            for s in [-1., 1.] {
                block(
                    land,
                    origin + vec3(0., 3.7, 19. * s),
                    vec3(1.1, 7., 1.1),
                    STEEL,
                );
                block(
                    &mut geo.fire,
                    origin + vec3(0., 7.3, 19. * s),
                    Vec3::splat(1.7),
                    0xb53b21,
                );
            }
        }
    }
}

fn airport(geo: &mut Geometry) {
    for x in [-1670., 1670.] {
        let mut mesh = Batch::default();
        let edge = |n: usize, k: usize| {
            let t = n as f32 / 5.;
            let (sin, cos) = (k as f32 * TAU / 8.).sin_cos();
            let r = 2.35 - 1.65 * t;
            vec3(19. * t, -6. * t * t + r * cos, r * sin)
        };
        for n in 0..5 {
            for k in 0..8 {
                mesh.quad(
                    edge(n, k),
                    edge(n, k + 1),
                    edge(n + 1, k + 1),
                    edge(n + 1, k),
                    if n % 2 == 0 { 0xf06c25 } else { PALE },
                );
            }
        }
        geo.moving.push((
            mesh,
            Motion::Industry(Machine::Sock {
                pole: vec3(x, 13.1, 1870.),
            }),
        ));
    }
    for (index, lane) in LANES.into_iter().enumerate() {
        for i in 0..=if index == 2 { 2 } else { 3 } {
            let mut m = Batch::default();
            for s in [-1., 1.] {
                for end in [-1., 1.] {
                    m.block(vec3(end * 2.65, 0.86, s * 2.), vec3(1.85, 1.72, 1.), IRON);
                }
            }
            m.block(
                vec3(0., 1.7, 0.),
                vec3(8., 1.32, 4.6),
                if i == 0 { AMBER } else { STEEL },
            );
            if i == 0 {
                m.block(vec3(-0.48, 3.55, 0.), vec3(4.8, 2.7, 4.1), 0x293f4c);
                m.block(vec3(-0.48, 5., 0.), vec3(5.2, 0.52, 4.45), AMBER);
                m.block(vec3(-1.1, 5.6, 0.), Vec3::splat(0.98), 0xff6018);
            } else {
                m.block(vec3(4.9, 1.3, 0.), vec3(3.6, 0.8, 0.7), IRON);
                m.block(
                    vec3(0., 3.68, 0.),
                    vec3(7.5, 2.85, 4.),
                    [AMBER, PALE, OXIDE, ENAMEL][i],
                );
                for end in [-1., 1.] {
                    m.block(vec3(end * 2., 3.69, 0.), vec3(0.44, 3., 4.14), STEEL);
                }
            }
            geo.moving.push((
                m,
                Motion::Industry(Machine::Tractor {
                    lane,
                    lag: i as f32 * 10.,
                }),
            ));
        }
        // Broken white edge lines and double amber loading stops.
        for side in [-1., 1.] {
            let n = (2. * lane.half / 13.).floor() as usize;
            for i in 0..n {
                let offset = (i as f32 + 0.5) / n as f32 * 2. - 1.;
                let at = lane.centre + vec2(offset * lane.half, (lane.radius + 4.6) * side);
                let (w, ink) = if i == 1 || i + 2 == n {
                    (11., AMBER)
                } else {
                    (7., PALE)
                };
                block(&mut geo.land, point(at, 0.17), vec3(w, 0.035, 0.84), ink);
            }
        }
    }
}
// Planters and kiosks follow the kerb. The processional path to the compass
// rose, its inlaid stonework and both avenues remain clear all the way through.
fn square(board: &Board, geo: &mut Geometry) {
    let land = &mut geo.land;
    let centre = ground(board, vec2(81., -71.));
    for (y, b, t, h, ink) in [
        (-1.2, 27., 27., 2., 0x806954),
        (0.8, 24., 24., 1., PALE),
        (1.8, 21.5, 21.5, 0.12, 0x437b84),
        (1.9, 6., 3., 4.5, 0xbda88b),
        (6.4, 4., 11., 2.6, 0x977859),
        (9., 10., 10., 0.37, 0x60a1a1),
        (9.4, 4., 1.6, 8., ENAMEL),
        (17.4, 4.8, 0., 4.5, AMBER),
    ] {
        land.taper(
            (centre + Vec3::Y * y) / METRES,
            b / METRES,
            t / METRES,
            h / METRES,
            16,
            ink,
        );
    }
    // Water pours from the upper bowl along the eight ribs of the basin.
    for n in 0..8 {
        let dir = point(Vec2::from_angle(TAU * n as f32 / 8.), 0.);
        let at = |i: f32| centre + dir * (9. + i * 1.32) + Vec3::Y * (9.3 - i * i * 0.31);
        for i in 0..5 {
            beam(land, at(i as f32), at(i as f32 + 1.), 0.76, 0.52, 0xadd5d3);
        }
    }
    // Cut lindens on the approach to the fountain and both south forecourts.
    for p in [
        vec2(130., -83.),
        vec2(130., -56.),
        vec2(130., -29.),
        vec2(51., -117.),
        vec2(80., -117.),
        vec2(109., -117.),
        vec2(33., 50.),
        vec2(33., 81.),
        vec2(-36., 50.),
        vec2(-36., 81.),
        vec2(-166., -108.),
        vec2(-166., -64.),
        vec2(-166., -25.),
        vec2(-139., 86.),
        vec2(-110., 86.),
        vec2(-81., 86.),
    ] {
        let root = ground(board, p);
        let key = woods::pattern(p.as_ivec2());
        let h = 11. + woods::byte(key, 1) * 4.;
        block(land, root, vec3(14., 2.8, 14.), 0x776656);
        block(land, root + Vec3::Y * 1.46, vec3(11., 0.3, 11.), 0x6d7e48);
        block(land, root + Vec3::Y * 5., vec3(1.4, 8., 1.4), 0x574236);
        let colour = mix(0x3a643a, 0x889044, woods::byte(key, 2));
        land.taper(
            (root + Vec3::Y * 5.9) / METRES,
            2. / METRES,
            7.1 / METRES,
            (h - 6.) / METRES,
            8,
            colour,
        );
        land.taper(
            (root + Vec3::Y * (h - 0.1)) / METRES,
            7.1 / METRES,
            2. / METRES,
            6.2 / METRES,
            8,
            tint(colour, 1.13),
        );
    }
    // Canvas roofs face the centre of the book market. One stall is rolled
    // back, exposing a matching timber trestle and stacked folios.
    for (row, z) in [44., 88.].into_iter().enumerate() {
        for j in 0..4 {
            let p = ground(board, vec2(59. + j as f32 * 19., z));
            let ink = [OXIDE, ENAMEL, 0xbf8845, 0x983d42][(row * 2 + j) % 4];
            block(land, p + Vec3::Y * 1.1, vec3(14., 2.3, 6.), 0x875237);
            for k in -2..3 {
                block(
                    land,
                    p + vec3(k as f32 * 2.5, 2.67, 0.),
                    vec3(2.3, 0.85, 4.8),
                    if k % 2 == 0 { PALE } else { ink },
                );
            }
            if j == 3 && row == 0 {
                continue;
            }
            for dx in [-7., 7.] {
                for dz in [-4., 4.] {
                    block(land, p + vec3(dx, 2.8, dz), vec3(0.61, 6.1, 0.61), 0x564130);
                }
            }
            for i in -3..=3 {
                let x = i as f32 * 2.4;
                for d in [-1., 1.] {
                    beam(
                        land,
                        p + vec3(x, 8.7, 0.),
                        p + vec3(x, 5.5, d * 6.6),
                        2.4,
                        0.55,
                        if i % 2 == 0 { ink } else { PALE },
                    );
                }
            }
        }
    }
    for x in [-144., -115., -86., -57., 53., 82., 111.] {
        for z in [-24., 24.] {
            let root = ground(board, vec2(x, z));
            block(land, root + Vec3::Y * 0.8, vec3(3.6, 3.2, 3.6), 0x715743);
            block(land, root + Vec3::Y * 6., vec3(0.76, 8., 0.76), IRON);
            block(land, root + Vec3::Y * 12.4, vec3(3., 1.1, 3.), ENAMEL);
            block(
                &mut geo.fire,
                root + Vec3::Y * 10.9,
                vec3(2.1, 2., 2.1),
                0xe6b274,
            );
        }
    }
}

fn container_stack(board: &Board, land: &mut Batch, p: Vec2, n: i32) {
    let root = ground(board, p);
    let key = woods::pattern(p.as_ivec2());
    let inks = [0x52767b, 0xb05e38, 0x927446, 0x893d32, 0x756d52, 0x4a586c];
    let ink = inks[(key as usize) % inks.len()];
    let h = 5.9 * n as f32;
    block(
        land,
        root + Vec3::Y * (h * 0.5 - 0.8),
        vec3(22., h + 1., 8.),
        ink,
    );
    for d in [-1., 1.] {
        block(
            land,
            root + vec3(d * 9.5, h * 0.5, 0.),
            vec3(0.86, h + 0.6, 8.2),
            tint(ink, 1.42),
        );
    }
    for x in -3..=3 {
        block(
            land,
            root + vec3(x as f32 * 2.5, h - 0.18, 0.),
            vec3(0.6, 0.38, 7.8),
            tint(ink, 1.15),
        );
    }
}

// Offset the storage rows to leave a vehicle aisle from the warehouses
// to the two overhead gantry rails. The crossing at z = 8320 stays open.
fn shipyard(board: &Board, geo: &mut Geometry) {
    let land = &mut geo.land;
    for (x, z, bays, rows) in [
        (-150., 8067., 4, 4),
        (123., 8103., 5, 4),
        (-106., 8180., 5, 3),
        (149., 8234., 4, 3),
        (-398., 8131., 3, 7),
        (395., 8586., 3, 9),
        (-257., 8419., 5, 6),
        (235., 8546., 5, 4),
        (-200., 8695., 3, 5),
        (265., 8822., 4, 4),
    ] {
        for i in 0..bays {
            for j in 0..rows {
                let p = vec2(
                    x + (i as f32 - (bays - 1) as f32 * 0.5) * 25.,
                    z + (j as f32 - (rows - 1) as f32 * 0.5) * 10.,
                );
                let seed = woods::pattern(p.as_ivec2());
                if !seed.is_multiple_of(6) {
                    container_stack(board, land, p, 1 + (seed % 3) as i32);
                }
            }
        }
    }
    // A striped gantry and suspended spreader above the repair slip.
    let root = ground(board, vec2(0., 8590.));
    let top = root + Vec3::Y * 67.;
    for sign in [-1., 1.] {
        let foot = ground(board, vec2(125. * sign, 8590.));
        block(land, foot + Vec3::Y * 2., vec3(12., 8., 88.), STEEL);
        for dir in [-1., 1.] {
            let base = foot + vec3(0., 5., 36. * dir);
            let apex = top + vec3(sign * 125., 0., 14. * dir);
            beam(land, base, apex, 9., 9., OXIDE);
            beam(
                land,
                base.lerp(apex, 0.63),
                apex - Vec3::X * sign * 25.,
                5.,
                5.,
                AMBER,
            );
            block(land, apex + Vec3::Y * 9., vec3(14., 11., 10.), PALE);
            block(
                &mut geo.fire,
                apex + Vec3::Y * 15.,
                Vec3::splat(2.),
                0xf75a36,
            );
        }
        for (h, w, colour) in [(0., 9., OXIDE), (6., 3., AMBER)] {
            block(
                land,
                top + vec3(0., h, 14. * sign),
                vec3(292., w, 8.),
                colour,
            );
        }
        for j in -5..=5 {
            block(
                land,
                top + vec3(j as f32 * 23., 0., sign * 18.2),
                vec3(5., 9.1, 1.),
                PALE,
            );
        }
    }
    let mut trolley = Batch::default();
    trolley.block(Vec3::ZERO, vec3(25., 6., 45.), AMBER);
    trolley.block(vec3(-5., -18., 0.), vec3(9., 9., 11.), STEEL);
    trolley.block(vec3(-5., -18., 0.), vec3(9.5, 4., 11.5), 0x2b414d);
    for z in [-7., 7.] {
        trolley.block(vec3(0., -19., z), vec3(1., 39., 1.), IRON);
    }
    trolley.block(vec3(0., -38., 0.), vec3(9., 4., 33.), AMBER);
    trolley.block(vec3(0., -44., 0.), vec3(8., 8., 27.), ENAMEL);
    geo.moving.push((
        trolley,
        Motion::Industry(Machine::Trolley {
            origin: top + Vec3::Y * 11.,
        }),
    ));
    // The coastal sidings have different cargoes. Salt is stored under
    // white tarps and the coal heaps are dark with loose spoil at the foot.
    for side in [-1., 1.] {
        for (row, z) in [8042., 8219., 8488., 8696.].into_iter().enumerate() {
            let span = if side < 0. { 56. } else { 34. };
            let colour = if side < 0. { 0x493938 } else { 0xc5b8a5 };
            for n in 0..=(row % 2) {
                let p = vec2(side * 4420., z + 74. * n as f32);
                let at = ground(board, p);
                land.taper(
                    (at - Vec3::Y * 3.) / METRES,
                    span / METRES,
                    span * 0.24 / METRES,
                    (20. + 3. * row as f32) / METRES,
                    9,
                    tint(colour, 1. - 0.05 * n as f32),
                );
            }
        }
    }
}
// Crusher mouths are offset towards local -X, a little above the roof.
// The six-metre-per-second belt is one continuous moving load sequence,
// with a second cycle on the drifting discharge dust.
fn quarries(board: &Board, geo: &mut Geometry) {
    let sites = board.map.landmarks();
    let first = board.map.site_count() - sites.len();
    for (index, site) in sites.iter().enumerate() {
        if site.kind != maps::LandmarkKind::Crusher {
            continue;
        }
        let centre = Vec2::from(site.centre);
        if board.ruined_at(centre / METRES) {
            continue;
        }
        let feed = match site.name {
            "Ore mill" => vec2(157., -6718.),
            "Rock breaker" => vec2(-118., -6710.),
            "Limestone mill" => vec2(-105., 6725.),
            "West washery" => vec2(-3601., 3010.),
            "East washery" => vec2(3519., -3014.),
            _ => continue,
        };
        let top = board.map.roof_elevations(first + index).unwrap()[1] * METRES / board.scale;
        let mouth = point(centre - Vec2::X * site.size[0] * 0.27, top);
        let start = ground(board, feed) + Vec3::Y * 10.;
        let end = mouth + Vec3::Y * 8.2;
        let slate = if centre.y > 6000. { 0xbb9368 } else { 0x854734 };
        let land = &mut geo.land;
        let direction = (end - start).normalize();
        let side = direction.cross(Vec3::Y).normalize();
        let up = side.cross(direction);
        let n = (start.distance(end) / 32.).ceil() as i32;
        // Concrete receiver, rubber bed, timber screen and the high safety rail.
        block(land, start - Vec3::Y * 7.7, vec3(24., 11., 24.), STEEL);
        block(land, start - Vec3::Y * 2.8, vec3(25., 1.3, 25.), AMBER);
        block(land, start - Vec3::Y * 1.2, vec3(22., 2.4, 22.), IRON);
        beam(land, start - up * 1.72, end - up * 1.72, 13.4, 3., STEEL);
        beam(land, start, end, 8.9, 0.7, IRON);
        for s in [-1., 1.] {
            let edge = side * s * 6.;
            beam(land, start + edge, end + edge, 1.5, 2.7, OXIDE);
            beam(
                land,
                start + edge + up * 3.4,
                end + edge + up * 3.4,
                0.85,
                0.81,
                AMBER,
            );
            for k in 0..=n * 3 {
                let p = start.lerp(end, k as f32 / (n * 3) as f32) + edge;
                beam(land, p, p + up * 3.5, 0.72, 0.88, AMBER);
            }
        }
        for i in 1..n {
            let span = start.lerp(end, i as f32 / n as f32);
            // A short cantilever delivers the load into the live hopper.
            if board
                .map
                .structure_at(board.pos(span.xz() / METRES))
                .is_some()
            {
                continue;
            }
            let cross = side * 5.3;
            let base = ground(board, span.xz()) - Vec3::Y * 2.;
            for s in [-1., 1.] {
                beam(land, base + s * cross, span + s * cross, 2.1, 2.4, STEEL);
                beam(
                    land,
                    base + s * cross,
                    span - s * cross - Vec3::Y * 3.,
                    1.6,
                    1.7,
                    OXIDE,
                );
            }
            beam(
                land,
                span - cross - up * 3.,
                span + cross - up * 3.,
                3.,
                2.2,
                AMBER,
            );
        }
        // Spoil accumulates on the intake side, leaving an open run for trucks.
        for i in 0..6 {
            let key = woods::pattern(ivec2(i, index as i32));
            let pos = feed + side.xz() * (22. + 12. * woods::byte(key, 0))
                - direction.xz() * (i as f32 * 9.);
            if board.map.structure_at(board.pos(pos / METRES)).is_some() {
                continue;
            }
            let foot = ground(board, pos) - Vec3::Y * 2.;
            let r = 11. + woods::byte(key, 1) * 8.;
            land.taper(
                foot / METRES,
                r / METRES,
                r * 0.22 / METRES,
                r * 0.54 / METRES,
                7,
                tint(slate, 1. + woods::byte(key, 2) * 0.47),
            );
        }
        // A loaded scraper chain, with individual heaps fading into each end.
        for i in 0..n {
            let mut mesh = Batch::default();
            mesh.block(vec3(0., 0.64, 0.), vec3(10., 0.9, 8.6), AMBER);
            for (x, z, r) in [(2., -0.8, 3.5), (-2.4, 0.5, 3.1)] {
                mesh.taper(vec3(x, 1., z), r, r * 0.48, r * 0.79, 6, tint(slate, 1.43));
            }
            geo.moving.push((
                mesh,
                Motion::Industry(Machine::Conveyor {
                    from: start,
                    to: end,
                    phase: i as f32 / n as f32,
                }),
            ));
        }
        for i in 0..3 {
            let mut mesh = Batch::default();
            for (x, h, r) in [
                (-4., 1., 15.),
                (8., 4., 11.),
                (1., 10., 10.),
                (13., 15., 7.),
            ] {
                let ink = if centre.y > 6000. { 0xffebc6 } else { 0xe2b185 };
                plume(&mut mesh, vec3(x, h, 0.2 * r), r, ink);
            }
            geo.dust.push((
                mesh,
                Motion::Industry(Machine::Powder {
                    source: mouth + Vec3::Y * 2.,
                    phase: i as f32 / 3.,
                }),
            ));
        }
    }
}

// Delineate exposed cuts with a weathered steel rail. Every sixth sleeper
// carries a black and amber arrow and a small lamp above the top rail.
fn railing(board: &Board, geo: &mut Geometry, from: Vec2, to: Vec2, side: f32) {
    let axis = (to - from).normalize();
    let out = axis.perp() * side;
    let n = (from.distance(to) / 12.).ceil() as i32;
    let mut last = None;
    for i in 0..=n {
        let p = from.lerp(to, i as f32 / n as f32);
        let q = board.pos(p / METRES);
        if near_lane(board.map, Vec2::from(q), true, 3.)
            || near_lane(board.map, Vec2::from(q), false, 3.)
            || board.map.structure_at(q).is_some()
        {
            last = None;
            continue;
        }
        let at = ground(board, p);
        let rail = at + Vec3::Y * 2.3;
        block(&mut geo.land, at + Vec3::Y * 0.8, vec3(1.3, 4., 1.3), IRON);
        if let Some(prior) = last {
            beam(&mut geo.land, prior, rail, 0.82, 0.96, 0x979181);
            beam(
                &mut geo.land,
                prior - Vec3::Y * 1.3,
                rail - Vec3::Y * 1.3,
                0.52,
                0.56,
                STEEL,
            );
        }
        last = Some(rail);
        if i % 6 == 2 {
            let centre = at + Vec3::Y * 5.3;
            let edge = point(axis, 0.) * 6.;
            block(&mut geo.land, centre, vec3(0.85, 7., 0.85), IRON);
            beam(&mut geo.land, centre - edge, centre + edge, 1., 5.6, AMBER);
            for j in -1..=1 {
                let base = centre + point(out, 0.) * 0.58 + point(axis, 0.) * (j as f32 * 3.6);
                for sign in [-1., 1.] {
                    let tip = base + point(axis * 1.45, 0.);
                    let end = base + point(-axis * 0.78, sign * 2.32);
                    beam(&mut geo.land, tip, end, 0.23, 1.35, IRON);
                }
            }
            block(
                &mut geo.fire,
                centre + Vec3::Y * 4.,
                Vec3::splat(1.6),
                0xff9e38,
            );
        } else if i % 2 == 0 {
            block(
                &mut geo.land,
                rail + Vec3::Y * 0.57,
                vec3(1.6, 0.72, 1.6),
                AMBER,
            );
        }
    }
}

fn pit_edges(board: &Board, geo: &mut Geometry) {
    // Use the actual bends to place a steel crash rail on the exposed
    // shoulder. A separate gravel edge follows the benches below.
    for segment in &board.map.secondary_roads {
        let [a, b] = segment.map(|p| Vec2::from(p) * (METRES / board.scale));
        if a.x.min(b.x) > 690. || a.x.max(b.x) < -690. || a.y.abs().max(b.y.abs()) < 6720. {
            continue;
        }
        let n = (a.distance(b) / 50.).ceil() as usize;
        let normal = (b - a).normalize_or_zero().perp();
        for i in 0..n {
            let p = a.lerp(b, i as f32 / n as f32);
            if (p.y.abs() - 6870.).abs() > 130. || p.x.abs() > 650. {
                continue;
            }
            let q = a.lerp(b, (i + 1) as f32 / n as f32);
            let s = if p.y * normal.y > 0. { -1. } else { 1. };
            let edge = normal * s * 7.;
            railing(board, geo, p + edge, q + edge, -s);
        }
    }
    for (a, b, side) in [
        (vec2(-257., -6700.), vec2(-131., -6792.), 1.),
        (vec2(-131., -6792.), vec2(106., -6830.), 1.),
        (vec2(106., -6830.), vec2(269., -6791.), 1.),
        (vec2(-522., 6753.), vec2(-294., 6812.), -1.),
        (vec2(-294., 6812.), vec2(-27., 6774.), -1.),
        (vec2(-27., 6774.), vec2(96., 6695.), -1.),
        (vec2(4., -6472.), vec2(33., -6531.), -1.),
        (vec2(15., 6481.), vec2(18., 6546.), 1.),
        (vec2(-3529., 2984.), vec2(-3518., 3162.), 1.),
        (vec2(3483., -2988.), vec2(3472., -3165.), 1.),
    ] {
        railing(board, geo, a, b, side)
    }
    for (x, z, loaded) in [
        (-89., -6450., true),
        (-70., -6450., false),
        (-32., -6450., true),
        (-98., 6439., false),
        (-60., 6439., true),
        (-3544., 3038., true),
        (-3527., 3038., false),
        (3504., -3046., true),
        (3522., -3046., true),
    ] {
        let base = ground(board, vec2(x, z));
        let land = &mut geo.land;
        for s in [-1., 1.] {
            for axle in [-7., 4., 8.] {
                block(
                    land,
                    base + vec3(s * 4., 1.54, axle),
                    vec3(2.1, 4., 3.9),
                    IRON,
                );
            }
            block(
                land,
                base + vec3(s * 4.6, 6., 3.),
                vec3(1.2, 4., 15.),
                AMBER,
            );
        }
        for (y, z0, w, h, d, ink) in [
            (3.5, 0., 8., 2.6, 20., OXIDE),
            (5.2, 3., 8.5, 1.1, 15., IRON),
            (6., 10., 9., 4., 1.2, AMBER),
            (5.6, -7., 8., 3., 6., AMBER),
            (7., -7., 7.9, 1.6, 6.1, 0x35495a),
            (8.3, -7., 9., 1., 7., AMBER),
        ] {
            block(land, base + vec3(0., y, z0), vec3(w, h, d), ink);
        }
        if loaded {
            for shift in [0., 5.] {
                land.taper(
                    (base + vec3(0., 5.4, shift)) / METRES,
                    4.1 / METRES,
                    2.4 / METRES,
                    3.3 / METRES,
                    7,
                    0x774b34,
                );
            }
        }
    }
}

fn plume(mesh: &mut Batch, centre: Vec3, radius: f32, ink: u32) {
    // Layers of radial alpha avoid faceted opaque sides at steep angles.
    for normal in [Vec3::Y, Vec3::X, Vec3::Z] {
        let (u, v) = normal.any_orthonormal_pair();
        let rim = |i: i32| {
            let (s, c) = (i as f32 * TAU / 12.).sin_cos();
            centre + (u * s + v * c) * radius
        };
        for i in 0..12 {
            mesh.shaded_tri_alpha(
                [centre, rim(i), rim(i + 1)],
                [ink; 3],
                [Vec3::Y; 3],
                [0.95, 0., 0.],
            );
        }
    }
}

#[test]
fn baggage_trains_follow_their_stands_clear_of_taxiways() {
    use maps::airfield::{TAXI_WIDTH, taxiways};
    let board = Board::new(1);
    for lane in LANES {
        for n in 0..512 {
            let d = 2. * (lane.half * 2. + PI * lane.radius) * n as f32 / 512.;
            let (p, heading) = lane.at(d);
            let (q, _) = lane.at(d - 10.);
            assert!(heading.is_normalized());
            assert!((9.6..10.01).contains(&p.distance(q)));
            assert!(board.map.structure_at(board.pos(p / METRES)).is_none());
            assert!(p.distance(vec2(p.x.signum() * 133., 1526.)) > 51.);
            for [a, b] in taxiways() {
                let [a, b] = [a, b].map(Vec2::from);
                let t = (p - a).dot(b - a) / a.distance_squared(b);
                assert!(
                    p.distance(a.lerp(b, t.clamp(0., 1.))) > TAXI_WIDTH * 0.5 + 5.,
                    "lane overlaps {p}"
                );
            }
        }
    }
}

#[test]
fn live_crushers_receive_moving_ore_and_shut_down_when_ruined() {
    let mut board = Board::new(2);
    let mut live = Geometry::default();
    quarries(&board, &mut live);
    assert!(live.moving.len() > 15);
    assert_eq!(live.dust.len(), 15);
    for (mesh, _) in &live.dust {
        assert!(
            mesh.colors
                .as_chunks::<3>()
                .0
                .iter()
                .all(|tri| tri[0][3] > 0. && tri[1][3] == 0. && tri[2][3] == 0.)
        );
    }
    for (_, motion) in &live.moving {
        let Motion::Industry(machine) = motion else {
            panic!()
        };
        let first = machine.pose(19.);
        assert_ne!(first, machine.pose(21.));
        assert_eq!(machine.pose(19.), first);
    }
    board.ruins = vec![true; board.map.site_count()];
    let mut damaged = Geometry::default();
    quarries(&board, &mut damaged);
    assert!(damaged.moving.is_empty() && damaged.dust.is_empty());
}

#[test]
fn production_equipment_stays_back_from_the_approach_lanes() {
    for (id, centre) in [
        (1, vec2(-6076., -4800.)),
        (2, vec2(-2633., 0.)),
        (2, vec2(2633., 0.)),
    ] {
        let board = Board::new(id);
        let mut geo = Geometry::default();
        draw(&board, &mut geo);
        let mut tall = false;
        for &[x, y, z] in &geo.land.points {
            let p = vec2(x, z);
            if (p * METRES).distance(centre) < 75. {
                assert!(!near_lane(board.map, p * board.scale, false, 3.));
                assert!(!near_lane(board.map, p * board.scale, true, 3.));
                tall |= (y - board.surface(p)) * METRES > 2.;
            }
        }
        assert!(tall, "missing equipment by {centre}");
    }
}

// West edge, centre line and number of slots. Keep the apron markings
// around partly unloaded racks, too.
pub(super) const GLASS_BAYS: [(f32, f32, usize); 5] = [
    (-6172., -4734., 4),
    (-6089., -4734., 5),
    (-5980., -4747., 2),
    (-6110., -4823., 3),
    (-6004., -4823., 4),
];

fn glass_racks(board: &Board, land: &mut Batch) {
    // Portal hoist on the export apron, with a sliding hook and vacuum
    // lifting bar. Leave a walkable gap between the rack and the bogies.
    let at = |x: f32, z: f32| ground(board, vec2(x, z - 4800.));
    let [a, b] = [55., 82.].map(|z| at(-6101., z));
    for p in [a, b] {
        block(land, p + Vec3::Y * 0.88, vec3(10., 1.72, 3.), IRON);
        for s in [-1., 1.] {
            beam(
                land,
                p + Vec3::X * (s * 3.7),
                p + Vec3::Y * 11.,
                1.28,
                1.4,
                AMBER,
            );
            block(land, p + vec3(s * 3.4, 1.1, 0.), vec3(2.4, 1.6, 3.1), STEEL);
        }
    }
    for x in [-1.7, 1.7] {
        let d = vec3(x, 11., 0.);
        beam(land, a + d, b + d, 1.3, 1.9, 0xd1802c);
    }
    let carriage = a.lerp(b, 0.43);
    block(land, carriage + Vec3::Y * 12.3, vec3(6., 1.7, 5.), 0xd1c49d);
    for s in [-1., 1.] {
        let foot = carriage + vec3(0., 4.6, s * 1.5);
        beam(land, foot, foot + Vec3::Y * 7., 0.28, 0.28, IRON);
    }
    block(land, carriage + Vec3::Y * 4.6, vec3(7., 0.82, 3.9), AMBER);
    // Slatted shipping crates and partly emptied stillages alongside the
    // doorways. The strip directly in front of each workshop stays open.
    for (x, z, count) in [
        (-6209., -29., 5),
        (-6164., -36., 2),
        (-6178., 93., 3),
        (-6058., 91., 5),
        (-5933., -24., 2),
        (-5990., 66., 2),
    ] {
        for i in 0..count {
            let p = at(x + i as f32 * 8.4, z);
            let h = if i % 3 == 1 { 4.4 } else { 2.3 };
            block(
                land,
                p + Vec3::Y * h * 0.5,
                vec3(7., h, 5.),
                if i % 2 == 0 { 0x956334 } else { 0xc18f54 },
            );
            for dx in [-2., 2.] {
                block(
                    land,
                    p + vec3(dx, h * 0.5, 0.),
                    vec3(0.43, h + 0.19, 5.22),
                    0x453c39,
                );
            }
        }
    }

    for (bay, (x, z, slots)) in GLASS_BAYS.into_iter().enumerate() {
        for slot in 0..slots {
            if (slot + 2 * bay) % 5 == 2 {
                continue;
            }
            let p = ground(board, vec2(x + 7. + 14. * slot as f32, z));
            let full = (slot + bay) % 4 != 1;
            // Inclined sheet stacks on a welded A frame. The exposed top
            // edges pick up brighter, blue-green light than the faces.
            block(land, p + Vec3::Y * 0.42, vec3(11., 0.86, 5.2), IRON);
            for sign in [-1., 1.] {
                for cross in [-4.2, 4.2] {
                    let peak = p + vec3(cross, 4.6, 0.);
                    beam(
                        land,
                        peak,
                        p + vec3(cross, 0.58, sign * 2.),
                        0.42,
                        0.45,
                        AMBER,
                    );
                }
                if full {
                    let shade = [0x447776, 0x73a7a4, 0x528790][(bay + slot) % 3];
                    let base = p + vec3(0., 0.8, sign * 2.12);
                    let top = p + vec3(0., 4.35, sign * 0.54);
                    beam(land, base, top, 10.4, 0.5, shade);
                    block(land, top, vec3(10.4, 0.18, 0.54), 0xbadbd1);
                    for strap in [-3.1, 3.1] {
                        let d = vec3(strap, 0., sign * 0.31);
                        beam(land, base + d, top + d, 0.23, 0.17, 0x3e4946);
                    }
                }
            }
            block(land, p + Vec3::Y * 4.58, vec3(10., 0.32, 0.56), STEEL);
        }
    }
}

// The pipe racks break at service entrances. Paired water and return
// lines turn down into the ground at the last support.
pub(super) const PIPE_RUNS: [(f32, usize); 4] = [(2406., 3), (2536., 8), (2758., 8), (2998., 12)];
pub(super) const SUPPORT_PITCH: f32 = 18.;

fn mill_pipes(board: &Board, land: &mut Batch) {
    for sign in [-1., 1.] {
        for (start, count) in PIPE_RUNS {
            let pos = |i: usize| ground(board, vec2(start + i as f32 * SUPPORT_PITCH, 31.) * sign);
            for i in 0..=count {
                let p = pos(i);
                block(land, p + Vec3::Y * 0.42, vec3(2.8, 1.25, 6.8), 0x958476);
                block(land, p + Vec3::Y * 1.94, vec3(1.4, 2.3, 1.8), IRON);
                block(land, p + Vec3::Y * 3.12, vec3(1.6, 0.61, 6.1), 0x655247);
                for side in [-1., 1.] {
                    let off = vec3(0., 4.25, side * 1.36);
                    let ink = if side < 0. { 0xa55836 } else { 0x798683 };
                    let a = p + off;
                    if i == 0 || i == count {
                        block(land, a - Vec3::Y * 2.1, vec3(1.7, 4.3, 1.7), ink);
                    }
                    if i < count {
                        let b = pos(i + 1) + off;
                        // Vertical sections seat flush inside the square
                        // joints even when adjacent spans change grade.
                        let radius = if side < 0. { 0.87 } else { 0.71 };
                        let rim = |n: usize| {
                            let (z, y) = (TAU * n as f32 / 8.).sin_cos();
                            vec3(0., y, z * sign) * radius
                        };
                        for n in 0..8 {
                            let (r, s) = (rim(n), rim(n + 1));
                            let [l, m, h, k] = [a + r, a + s, b + s, b + r].map(|p| p / METRES);
                            land.quad(l, m, h, k, ink);
                        }
                    }
                    block(
                        land,
                        a,
                        vec3(0.74, 2.04, 2.06),
                        if i % 4 == 0 { AMBER } else { STEEL },
                    );
                }
            }
        }
    }
}

#[test]
fn each_pallet_and_pipe_footing_clears_the_roads_and_structures() {
    for id in [1, 2] {
        let board = Board::new(id);
        let mut land = Batch::default();
        if id == 1 {
            glass_racks(&board, &mut land);
        } else {
            mill_pipes(&board, &mut land);
        }
        for &[x, _, z] in &land.points {
            let p = vec2(x, z) * board.scale;
            assert!(
                !near_lane(board.map, p, false, 4.)
                    && !near_lane(board.map, p, true, 4.)
                    && board.map.structure_at(p.into()).is_none()
                    && !board.rail_intersects(Rect::from_center_size(p, Vec2::ZERO), 4.),
                "industry clutter at {}",
                vec2(x, z) * METRES
            );
        }
    }
}

#[test]
fn outlying_service_equipment_is_clear_of_the_cinder_routes() {
    let board = Board::new(maps::airfield::BOARD);
    let mut geo = Geometry::default();
    board.outlying_equipment(&mut geo);
    for at in [
        vec2(-5711., -69.),
        vec2(-5711., 69.),
        vec2(-5612., 4621.),
        vec2(-7153., 461.),
        vec2(-7468., 676.),
        vec2(-687., 5259.),
    ] {
        assert!(
            geo.land
                .points
                .iter()
                .any(|&v| (Vec3::from(v).xz() * METRES - at).length() < 30.),
            "empty yard at {at}"
        );
    }
    for &[x, _, z] in &geo.land.points {
        let p = vec2(x, z) * board.scale;
        assert!(
            !near_lane(board.map, p, true, 14.)
                && !near_lane(board.map, p, false, 14.)
                && board.map.structure_at(p.into()).is_none()
                && !board.rail_intersects(Rect::from_center_size(p, Vec2::ZERO), 5.),
            "blocked approach at {}",
            vec2(x, z) * METRES
        );
    }
}
