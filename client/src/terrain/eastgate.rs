//! Black Isle's stock fair. The open sale rings, hurdles and shade cloth
//! form a landmark on the uphill side of the junction without adding cover.
use super::*;
use water::METRES;
use woods::{byte, pattern};
const U: f32 = 1. / METRES;
const MARKET: Vec2 = vec2(6020., 4084.);
const GROVE: Vec2 = vec2(5610., 4105.);

const DRIVEWAYS: [Vec2; 2] = [vec2(5844., 4144.), vec2(5960., 4300.)];
pub(super) fn reserved(p: Vec2) -> bool {
    // Keep hedgerows off both approaches, even where the nearest road
    // centreline veers away from the farm track.
    DRIVEWAYS.iter().any(|&q| p.distance_squared(q) < 90. * 90.)
        || [MARKET, GROVE]
            .into_iter()
            .any(|q| (p - q).abs().max_element() < 169.)
}

pub(super) fn draw(b: &Board, geo: &mut Geometry) {
    if b.id != 0 {
        return;
    }
    let mesh = &mut geo.land;
    let foot = |p: Vec2| point(p * U, b.surface(p * U));
    let at = |x, z| MARKET + vec2(x, z);
    let lane = |mesh: &mut Batch, p: Vec2, q: Vec2, w: f32| {
        let n = (q - p).normalize().perp() * (w * 0.5);
        b.drape(
            mesh,
            [p - n, p + n, q + n, q - n].map(|v| v * U),
            0.216,
            0xae925f,
        );
    };
    let [link, south] = DRIVEWAYS.map(|q| roads::connection(b.map, q));
    let tracks = [[link, at(-74., 17.)], [at(-9., 81.), south]];
    lane(mesh, link, at(-74., 17.), 12.);
    lane(mesh, at(-74., 17.), at(98., 17.), 13.);
    lane(mesh, at(-9., -91.), at(-9., 81.), 10.);
    lane(mesh, at(-9., 81.), south, 9.);
    for (k, c) in [at(-58., -29.), at(42., -38.)].into_iter().enumerate() {
        let r = if k == 0 { 32. } else { 40. };
        let p = |i: i32| c + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.) * r;
        let seed = pattern(c.as_ivec2());
        for j in 0..12 {
            let a = p(j);
            let d = p(j + 1);
            b.drape(
                mesh,
                [c, c, a, d].map(|v| v * U),
                0.157,
                if k == 0 { 0x9f865b } else { 0x7d7d45 },
            );
            if j != 3 {
                b.fence(mesh, [a * U, d * U], Fence::Paddock, seed, None);
            }
            b.thicket(
                mesh,
                (c + (a - c) * 1.22) * U,
                3.4 * U,
                pattern(ivec2(j, 21)),
            );
        }
        for i in 0..12 {
            let s = pattern(ivec2(seed as i32, i));
            let p = foot(c + Vec2::from_angle(i as f32 * 2.4) * (r * (0.24 + 0.49 * byte(s, 1))));
            let sign = if s & 1 == 0 { 1. } else { -1. };
            let coat = if i % 3 == 0 { 0x9a6747 } else { 0xe1d2b1 };
            for x in [-0.92, 0.92] {
                for z in [-0.48, 0.48] {
                    mesh.block(
                        p + vec3(x, 0.61, z) * U,
                        vec3(0.28, 1.55, 0.25) * U,
                        0x544536,
                    );
                }
            }
            mesh.block(p + Vec3::Y * 1.54 * U, vec3(2.85, 1.46, 1.43) * U, coat);
            mesh.block(
                p + vec3(1.65 * sign, 1.52, 0.) * U,
                vec3(0.9, 0.91, 0.86) * U,
                0x47352f,
            );
        }
    }
    // Produce awnings, with alternating seams and an open route between stalls.
    for i in 0..7 {
        let c = at(-73. + i as f32 * 24., 42.);
        let base = foot(c);
        for x in [-8., 8.] {
            for z in [-5., 5.] {
                mesh.block(
                    base + vec3(x, 2.6, z) * U,
                    vec3(0.54, 9., 0.54) * U,
                    0x604735,
                );
            }
        }
        mesh.block(base + Vec3::Y * 1.1 * U, vec3(15.8, 2.8, 4.) * U, 0x8b6441);
        for j in 0..6 {
            let dye = if j % 2 == 0 {
                0xeed5a1
            } else {
                [0xb0422a, 0x346359, 0xde9632][i as usize % 3]
            };
            let x = j as f32 * 3. - 9.;
            let lift = |x, z, h| base + vec3(x, h, z) * U;
            for sign in [-1., 1.] {
                mesh.quad(
                    lift(x, sign * 7., 6.2),
                    lift(x + 3., sign * 7., 6.2),
                    lift(x + 3., 0., 9.),
                    lift(x, 0., 9.),
                    dye,
                );
            }
        }
    }
    for i in 0..4 {
        let p = foot(at(109., -59. + i as f32 * 22.));
        mesh.taper(
            p - Vec3::Y * 2. * U,
            8.1 * U,
            8.1 * U,
            21. * U,
            10,
            0x9b8f74,
        );
        mesh.taper(
            p + Vec3::Y * 19. * U,
            8.5 * U,
            0.7 * U,
            5. * U,
            10,
            0x99472b,
        );
        mesh.taper(
            p + Vec3::Y * 13. * U,
            8.3 * U,
            8.3 * U,
            1.3 * U,
            10,
            0x504e4b,
        );
    }
    for hedge in [0, 1, 2] {
        for i in 0..23 {
            let s = pattern(ivec2(i, hedge));
            let p = match hedge {
                0 => at(-112. + i as f32 * 11., -99. + 9. * byte(s, 1)),
                1 => at(137. + 9. * byte(s, 0), -96. + i as f32 * 8.),
                _ => at(-115. + i as f32 * 11., 69. + 10. * byte(s, 1)),
            };
            if tracks
                .iter()
                .any(|&[a, d]| roads::project(p, a, d).distance(p) < 14.)
                || (hedge == 2 && (p.x - MARKET.x + 9.).abs() < 14.)
            {
                continue;
            }
            b.thicket(mesh, p * U, (4. + byte(s, 1) * 3.) * U, s);
            if i % 3 != 0 {
                b.plant_tree(
                    mesh,
                    p * U,
                    (13. + 9. * byte(s, 0)) * U,
                    6.4 * U,
                    0x536337,
                    Species::Poplar,
                );
            }
        }
    }
    lane(mesh, GROVE + vec2(-141., 29.), link, 8.);
    for i in 0..10 {
        let p = GROVE + vec2((i as f32 - 5.) * 19., 0.);
        b.field_path(
            mesh,
            p - Vec2::Y * 77.,
            p + Vec2::Y * 42.,
            11.,
            if i % 3 == 1 { 0x858142 } else { 0x64673a },
        );
        for j in 0..7 {
            let s = pattern(ivec2(i, j));
            let q = p + vec2(2. * byte(s, 1), j as f32 * 17. - 68.);
            if roads::project(q, GROVE + vec2(-141., 29.), link).distance(q) < 9. {
                continue;
            }
            b.plant_tree(
                mesh,
                q * U,
                (9. + byte(s, 3) * 5.) * U,
                6.7 * U,
                0x647a34,
                Species::Apple,
            );
        }
    }
}

#[test]
fn eastgate_activities_stay_out_of_the_junction() {
    let b = Board::new(0);
    for endpoint in DRIVEWAYS {
        let road = roads::connection(b.map, endpoint);
        assert!(reserved(road), "a verge could close the junction at {road}");
    }
    let mut geo = Geometry::default();
    draw(&b, &mut geo);
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        if (y - b.surface(p)) * b.scale > 1. {
            for local in [true, false] {
                assert!(
                    !near_lane(b.map, p * b.scale, local, 0.),
                    "market over lane at {}",
                    p * METRES
                );
            }
        }
    }
}
