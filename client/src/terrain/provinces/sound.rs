//! Winter service stops follow the pass. The docks stay low enough for
//! yard tugs to reach the open gate at each end of the loading lanes.
use super::*;
const FROST: u32 = 0xd2dcdb;
const AMBER: u32 = 0xe68424;
const STEEL: u32 = 0x495a67;

const STATIONS: [(Vec2, usize); 5] = [
    (vec2(-6500., -4720.), 0), // Glacier weather station
    (vec2(6510., -4700.), 1),  // Spur salt sheds
    (vec2(-5750., 5310.), 2),  // Sound coast radio
    (vec2(5790., 5080.), 3),   // Cove winter stores
    (vec2(-145., -6670.), 4),  // Pass rescue marker
];

pub(super) fn reserved(p: Vec2) -> bool {
    static ACCESS: std::sync::OnceLock<[Vec2; 5]> = std::sync::OnceLock::new();
    let links =
        ACCESS.get_or_init(|| STATIONS.map(|(p, _)| roads::connection(maps::scenery(3), p)));
    STATIONS.iter().zip(links).any(|(&(a, _), &b)| {
        a.distance_squared(p) < 56. * 56. || roads::project(p, a, b).distance_squared(p) < 23. * 23.
    })
}

pub(super) fn draw(site: &mut Site<'_>) {
    for (x, end, z, turn) in [
        (1715., 2230., 3400., 1940.),
        (-1545., -2400., 3800., -1750.),
    ] {
        let a = vec2(x, z);
        let b = vec2(end, z);
        let corner = vec2(turn, z);
        for (l, r) in [(a, b), (corner, vec2(turn, 3600.))] {
            let side = (r - l).normalize().perp();
            site.strip(l, r, 28., 0.15, 0x859294);
            site.strip(l, r, 19., 0.16, 0x535e64);
            for sign in [-1., 1.] {
                let d = side * sign * 3.;
                site.strip(l + d, r + d, 2., 0.179, 0x363e44);
            }
        }
        site.pad(b, 56., 42., 0x59676b);
        site.van(a.lerp(b, 0.06), b, if x < 0. { AMBER } else { 0x3a8b90 });
        for i in 0..9 {
            let p = a.lerp(b, i as f32 * 0.11 + 0.06);
            let t = p + vec2(0., -18. * x.signum());
            let base = site.foot(t);
            site.geo
                .land
                .taper(base, 0.7 * U, 0.4 * U, 13. * U, 6, STEEL);
            site.geo
                .fire
                .block(base + Vec3::Y * 13. * U, vec3(3., 1.5, 2.) * U, 0xffd67f);
        }
    }
    // Each station uses a different function and silhouette. Keep the
    // exposed road junctions clear of anything that could look like cover.
    for (p, kind) in STATIONS {
        let r = site.approach(p);
        winter_yard(site, p, r, kind);
        for i in [0.22, 0.44, 0.66, 0.88] {
            for sign in [-1., 1.] {
                let q = p.lerp(r, i) + (r - p).normalize().perp() * sign * 9.;
                if !site.clear(q, 1.) {
                    continue;
                }
                let foot = site.foot(q);
                site.geo
                    .land
                    .block(foot + Vec3::Y * 2. * U, vec3(0.7, 5., 0.7) * U, AMBER);
                site.geo
                    .land
                    .block(foot + Vec3::Y * 4. * U, vec3(0.8, 0.75, 0.8) * U, FROST);
            }
        }

        let root = site.foot(p);
        match kind {
            0 | 2 => {
                let h = if kind == 0 { 46. } else { 63. };
                for j in 0..7 {
                    let radius = 3.9 - j as f32 * 0.42;
                    site.geo.land.taper(
                        root + Vec3::Y * (h * j as f32 / 7. - 1.) * U,
                        radius * U,
                        (radius - 0.42) * U,
                        h / 7. * U,
                        6,
                        if j % 2 == 0 { RUBY } else { FROST },
                    );
                }
                let hub = root + Vec3::Y * h * U;
                site.geo.fire.block(hub, Vec3::splat(2.4 * U), 0xff5531);
                if kind == 0 {
                    let mut arms = Batch::default();
                    for j in 0..3 {
                        let u = Vec2::from_angle(std::f32::consts::TAU * j as f32 / 3.);
                        let arm = point(u * 11. * U, 0.);
                        let v = point(u.perp() * 0.62 * U, 0.);
                        arms.quad(-v, v, arm + v, arm - v, IRON);
                        arms.taper(arm - Vec3::Y * 2. * U, 1.1 * U, 2.6 * U, 4. * U, 6, AMBER);
                    }
                    moving(site.geo, arms, hub, Movement::CupRotor);
                } else {
                    for h in [26., 37., 47.] {
                        site.geo
                            .land
                            .block(root + Vec3::Y * h * U, vec3(23., 1.7, 1.7) * U, STEEL);
                        for s in [-1., 1.] {
                            site.geo.land.block(
                                root + vec3(10. * s, h, 0.) * U,
                                vec3(2., 8., 2.) * U,
                                LINEN,
                            );
                        }
                    }
                }
            }
            1 | 3 => {
                site.shed(p, 24., if kind == 1 { STEEL } else { RUBY });
                for j in 0..3 {
                    let foot = site.foot(p + vec2(19., (j as f32 - 1.) * 9.));
                    site.geo
                        .land
                        .taper(foot - Vec3::Y * 2. * U, 4. * U, 4. * U, 9. * U, 9, AMBER);
                    site.geo
                        .land
                        .taper(foot + Vec3::Y * 7. * U, 4. * U, 1. * U, 1.7 * U, 9, FROST);
                }
            }
            _ => {
                site.flag(p, 28., RUBY);
                for par in [-1., 1.] {
                    let foot = site.foot(p + Vec2::X * (par * 21.));
                    site.geo
                        .land
                        .block(foot + Vec3::Y * 4. * U, vec3(10., 11., 14.) * U, AMBER);
                    site.geo
                        .land
                        .block(foot + Vec3::Y * 10. * U, vec3(11., 1., 15.) * U, FROST);
                    site.geo
                        .land
                        .block(foot + vec3(0., 5., 7.1) * U, vec3(9., 2., 0.25) * U, IRON);
                }
            }
        }
        // Staggered slatted snow fences break up long unmarked drifts.
        let outward = (p - r).normalize();
        for j in -8..=8 {
            let q = p + outward * 36. + outward.perp() * (j as f32 * 7.);
            if !site.clear(q, 7.) {
                continue;
            }
            let a = site.foot(q);
            let b = site.foot(q + outward.perp() * 6.8);
            site.geo
                .land
                .block(a + Vec3::Y * 2. * U, vec3(1.2, 6., 1.2) * U, WOOD);
            for h in [0.7, 2.2, 3.7] {
                let l = Vec3::Y * h * U;
                let u = l + Vec3::Y * 1.1 * U;
                site.geo.land.quad(
                    a + l,
                    b + l,
                    b + u,
                    a + u,
                    if j % 4 == 0 { RUBY } else { WOOD },
                );
            }
        }
    }
}

// Ploughed loops, dirty melt water and snow caught in the lee of the fences.
fn winter_yard(site: &mut Site<'_>, p: Vec2, r: Vec2, kind: usize) {
    use woods::{byte, pattern};
    let axis = (r - p).normalize();
    let side = axis.perp();
    let hash = |a, b| pattern(ivec2(a, b) + p.as_ivec2());
    let yard = p + axis * 8.;
    let rim = |i: i32, edge: f32| {
        let a = std::f32::consts::TAU * i as f32 / 18.;
        let noise = byte(hash(i % 18, 3), 0);
        yard + axis * a.sin() * (21. + edge + noise * 4.)
            + side * a.cos() * (38. + edge + noise * 5.)
    };
    for i in 0..18 {
        let (a, b) = (rim(i, 0.), rim(i + 1, 0.));
        site.earth([yard, a, a.midpoint(b), b], 0.152, 0x64717a);
        site.earth([a, rim(i, 7.), rim(i + 1, 7.), b], 0.124, 0xa0a8ad);
        for d in [-7., -3.] {
            site.earth(
                [
                    rim(i, d),
                    rim(i, d + 1.7),
                    rim(i + 1, d + 1.7),
                    rim(i + 1, d),
                ],
                0.181,
                0x424a50,
            );
        }
    }
    let lane = |l: f32, h: f32| [yard + side * l, r + side * l, r + side * h, yard + side * h];
    site.earth(lane(-8., 8.), 0.168, 0x697177);
    for s in [-1., 1.] {
        site.earth(lane(s * 2., s * 4.), 0.187, 0x3e4751);
        site.earth(lane(s * 8., s * 11.), 0.125, 0xa9b3b9);
        let pit = p + side * 22. * s;
        if kind == 0 || kind == 2 {
            let base = site.foot(pit);
            let land = &mut site.geo.land;
            let size = if s < 0. { 17. } else { 10. };
            let shell = if s < 0. { 0xd1641c } else { 0xca8934 };
            let piece = |land: &mut Batch, at: Vec3, dims: Vec3, ink| {
                land.block(base + at * U, dims * U, ink)
            };
            piece(land, vec3(0., -1., 0.), vec3(size + 2., 7., 14.), STEEL);
            piece(land, vec3(0., 5., 0.), vec3(size, 7., 12.), shell);
            piece(land, vec3(0., 8.7, 0.), vec3(size + 1., 1.1, 13.), IRON);
            piece(land, vec3(0., 9.4, 0.), vec3(size, 0.8, 12.), FROST);
            for j in -2..=2 {
                piece(
                    land,
                    vec3(j as f32 * 1.2, 5., 6.2),
                    vec3(0.7, 3., 0.6),
                    IRON,
                );
            }
            piece(
                land,
                vec3(-size * 0.32, 10., -3.),
                vec3(1.2, 8., 1.2),
                STEEL,
            );
            site.geo.fire.block(
                base + vec3(size * 0.4, 7., 6.1) * U,
                Vec3::splat(1.6 * U),
                0xff974c,
            );
        }
        // The exposed summit has wind-scoured stones. Downslope, ragged
        // stands of spruce flank the service compound beyond its fences.
        for i in 0..6 {
            let key = hash(i, s as i32);
            let anchor =
                p + side * (s * (62. + byte(key, 1) * 108.)) - axis * (22. + byte(key, 0) * 102.);
            for j in 0..6 {
                let noise = hash(i, j);
                let q = anchor
                    + side * (byte(noise, 2) * 41. - 20.)
                    + axis * (byte(noise, 0) * 51. - 23.);
                if !site.clear(q, 12.) {
                    continue;
                }
                if kind == 0 && i % 2 == 0 || j == 0 {
                    snow_boulder(site, q, 4. + byte(noise, 1) * 6.);
                } else {
                    site.grove_tree(q, 12. + byte(noise, 3) * 13., true);
                }
            }
        }
    }
}

// A fractured shoulder below the snow, with a shallower, off-centre cap.
// Each toe follows the slope, including on the steep pass above Glacier.
fn snow_boulder(site: &mut Site<'_>, p: Vec2, radius: f32) {
    use woods::{byte, pattern};
    let seed = pattern(p.round().as_ivec2());
    let axis = Vec2::from_angle(std::f32::consts::TAU * byte(seed, 0));
    let width = 0.49 + 0.4 * byte(seed, 1);
    let height = radius * (0.35 + 0.31 * byte(seed, 2));
    let point_at = |offset: Vec2, rise: f32| {
        let q = (p + axis.rotate(offset * vec2(1., width)) * radius) * U;
        point(q, site.board.surface(q) + rise * height * U)
    };
    let top = point_at(vec2(0.14, -0.09), 1.);
    let sides = 6 + seed % 4;
    let rim = |i| {
        let k = pattern(ivec2(seed as i32, i as i32));
        let ray = Vec2::from_angle(-std::f32::consts::TAU * i as f32 / sides as f32);
        let d = ray * (0.66 + byte(k, 1) * 0.34);
        let shelf = 0.34 + byte(k, 2) * 0.35;
        [
            point_at(d, -0.15),
            point_at(d * (0.64 + byte(k, 0) * 0.24), shelf),
            point_at(d * (0.42 + byte(k, 3) * 0.18), shelf + 0.21),
        ]
    };
    let mesh = &mut site.geo.land;
    let start = mesh.points.len();
    let mut last = rim(0);
    for i in 1..=sides {
        let next = rim(i % sides);
        let [a, b, c] = last;
        let [d, e, f] = next;
        mesh.gradient(a, d, e, b, 0x313b45, STEEL);
        mesh.gradient(b, e, f, c, 0x8795a4, FROST);
        mesh.colored_tri(c, f, top, [FROST, FROST, 0xe0e9ec]);
        last = next;
    }
    mesh.rock(start);
    mesh.root(start, p * U);
}
