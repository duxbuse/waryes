//! The Royal Walk leads up from the fort gates. Small outlying courts
//! mark the six dispatch routes without replacing playable structures.
use super::*;
const ASH: u32 = 0x96866f;
const PALE: u32 = 0xd9c19a;
const SLATE: u32 = 0x53586a;
const VERDIGRIS: u32 = 0x36746c;

pub(super) fn draw(site: &mut Site<'_>) {
    let vigil = vec2(-6780., -5980.);
    let watch = vec2(-3520., 6540.);
    let mill = vec2(-6740., 3320.);
    let altar = vec2(6660., 5940.);
    let vault = vec2(3520., -6540.);
    let palisade = vec2(6740., -3320.);
    for (id, p) in [vigil, watch, mill, altar, vault, palisade]
        .into_iter()
        .enumerate()
    {
        let near = site.approach(p);
        site.strip(p, near, 12., 0.15, ASH);
        let delta = near - p;
        let steps = (delta.length() / 6.) as i32;
        for i in 0..steps {
            let q = p + delta * ((i as f32 + 0.5) / steps as f32);
            site.strip(q, q + delta.normalize() * 3.3, 10., 0.17, PALE)
        }
        let (w, d) = if p == vigil || p == altar {
            (161., 106.)
        } else {
            (108., 81.)
        };
        terraces(site, p, near, id, vec2(w, d));
        let flag = p + vec2(-w * 0.39, d * 0.33);
        site.flag(flag, 33., if p.x > 0. { VERDIGRIS } else { RUBY });
        for i in -4..=4 {
            let q = p + vec2(i as f32 * w * 0.09, -d * 0.39);
            if !site.clear(q, 6.) {
                continue;
            }
            let root = site.foot(q);
            site.geo.land.block(root, vec3(w * 0.084, 5., 3.5) * U, ASH);
            site.geo
                .land
                .block(root + Vec3::Y * 2.4 * U, vec3(w * 0.086, 0.7, 4.) * U, PALE);
        }
    }
    // Twin stair towers at Vigil face a row of shaded guard stalls.
    for s in [-1., 1.] {
        tower(site, vigil + vec2(s * 24., 19.), 24., SLATE);
        site.shed(
            vigil + vec2(s * 50., -17.),
            29.,
            if s > 0. { RUBY } else { SLATE },
        );
        brazier(site, vigil + vec2(s * 14., 32.));
    }
    tower(site, watch, 46., RUBY);
    for i in -1..=1 {
        let post = watch + vec2(27., i as f32 * 11.);
        brazier(site, post);
    }
    let p = site.foot(watch);
    site.geo
        .land
        .taper(p + Vec3::Y * 46. * U, 1.2 * U, 0.5 * U, 23. * U, 6, IRON);
    for i in 0..3 {
        site.geo.land.block(
            p + vec3(0., 53. + i as f32 * 6., 0.) * U,
            vec3(23. - i as f32 * 4., 1.3, 1.3) * U,
            LINEN,
        );
    }
    site.geo
        .fire
        .block(p + Vec3::Y * 69. * U, Vec3::splat(2. * U), 0xff9354);

    // The timber sail frames sit just in front of the mill drum.
    tower(site, mill, 28., VERDIGRIS);
    let hub = site.foot(mill) + vec3(0., 23., 11.5) * U;
    site.geo
        .land
        .block(hub - Vec3::Z * 5. * U, vec3(3., 3., 11.) * U, IRON);
    let mut sails = Batch::default();
    for j in 0..4 {
        let a = Vec2::from_angle(j as f32 * std::f32::consts::FRAC_PI_2);
        let v = |r: f32, t: f32| (a * r + a.perp() * t).extend(0.) * U;
        sails.quad(v(0., -0.6), v(21., -0.6), v(21., 0.6), v(0., 0.6), WOOD);
        for i in 0..7 {
            let r = 5. + i as f32 * 2.2;
            sails.quad(v(r, 0.5), v(r + 2., 0.5), v(r + 2., 5.3), v(r, 5.3), LINEN);
        }
    }
    moving(site.geo, sails, hub, Movement::Sails);
    // An old colonnade, a stepped vault and the pointed stockade.
    for i in 0..14 {
        let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.);
        let q = altar + d * vec2(41., 27.);
        let base = site.foot(q);
        let h = if i % 5 == 0 { 5. } else { 16. };
        site.geo
            .land
            .taper(base - Vec3::Y * U, 2.3 * U, 1.6 * U, (h + 1.) * U, 8, PALE);
        site.geo
            .land
            .block(base + Vec3::Y * h * U, vec3(5., 1.2, 5.) * U, ASH);
    }
    for p in [altar, vault] {
        let root = site.foot(p);
        for i in 0..4 {
            let w = 25. - i as f32 * 4.;
            site.geo.land.block(
                root + Vec3::Y * (i as f32 * 3. - 2.) * U,
                vec3(w, 5., w) * U,
                if i % 2 == 0 { ASH } else { PALE },
            );
        }
        site.geo.land.taper(
            root + Vec3::Y * 9. * U,
            5. * U,
            0.,
            18. * U,
            5,
            if p == vault { SLATE } else { VERDIGRIS },
        );
    }
    for i in -18..=18i32 {
        if i.abs() <= 3 {
            continue;
        }
        let p = palisade + vec2((i as f32) * 2.4, 13.);
        let a = site.foot(p);
        site.geo
            .land
            .taper(a - Vec3::Y * U, 1.1 * U, 1.1 * U, 10. * U, 5, WOOD);
        site.geo
            .land
            .taper(a + Vec3::Y * 9. * U, 1.1 * U, 0., 2.6 * U, 5, PALE);
    }
    for p in [
        vec2(1240., 823.),
        vec2(-1240., -757.),
        vec2(-140., -4210.),
        vec2(140., 4210.),
        vec2(-3610., -360.),
        vec2(3610., 365.),
    ] {
        garden(site, p);
    }
}

fn tower(site: &mut Site<'_>, p: Vec2, h: f32, roof: u32) {
    let foot = site.foot(p);
    let land = &mut site.geo.land;
    for (y, w, r, height, ink) in [
        (-6., 11., 10., 9., ASH),
        (3., 8.6, 7., h - 13., PALE),
        (h - 10., 9., 9., 2., IRON),
        (h - 8., 10., 0., 8., roof),
    ] {
        land.taper(foot + Vec3::Y * y * U, w * U, r * U, height * U, 8, ink);
    }
    for i in 0..8 {
        let d = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        let slit = foot + point(d * 7.6, h - 14.) * U;
        land.block(slit, vec3(1.1, 4.6, 1.1) * U, SLATE);
        if i % 2 == 0 {
            site.geo.fire.block(
                slit + point(d * 0.6, 0.) * U,
                vec3(0.72, 2.5, 0.72) * U,
                0xffba6d,
            );
        }
    }
}

fn brazier(site: &mut Site<'_>, p: Vec2) {
    let base = site.foot(p);
    site.geo
        .land
        .taper(base - Vec3::Y * U, 2.8 * U, 1.5 * U, 6. * U, 6, ASH);
    site.geo
        .land
        .taper(base + Vec3::Y * 5. * U, 1.5 * U, 3. * U, 2.5 * U, 7, IRON);
    for i in -1..=1 {
        site.geo.fire.taper(
            base + vec3(i as f32, 7.5, 0.) * U,
            1.5 * U,
            0.,
            if i == 0 { 5. } else { 2.6 } * U,
            5,
            if i == 0 { 0xffdf72 } else { 0xff6a29 },
        );
    }
}

fn garden(site: &mut Site<'_>, p: Vec2) {
    for s in [-1., 1.] {
        let q = p + Vec2::X * (s * 15.);
        if site.clear(q, 6.) {
            if s < 0. {
                site.flag(q, 29., RUBY)
            } else {
                brazier(site, q)
            }
        }
        for i in -1..=1 {
            let q = p + vec2(s * 32., i as f32 * 11.);
            if !site.clear(q, 10.) {
                continue;
            }
            site.framed_pad(q, vec2(21., 10.), 1.1, PALE, 0x495737);
            for dx in [-6., 0., 6.] {
                let tree = (q + Vec2::X * dx) * U;
                site.board.plant_tree(
                    &mut site.geo.land,
                    tree,
                    4.5 * U,
                    2.7 * U,
                    0x536d39,
                    Species::Apple,
                );
            }
        }
    }
}

// Irregular beds follow the back of the hill. A low stone lip breaks up
// the downhill face and each run ends at a lane or the edge of a grove.
fn terraces(site: &mut Site<'_>, p: Vec2, near: Vec2, id: usize, size: Vec2) {
    use woods::{byte, pattern};
    let hash = |a, b| pattern(ivec2(a, b) + (p * 0.1).as_ivec2());
    let axis = (p - near).normalize();
    let along = axis.perp();
    // Chamfered corners and a softer edge of disturbed soil.
    for (extra, lift, ink) in [
        (13., 0.105, 0x867954),
        (2., 0.118, 0x77684f),
        (-1., 0.143, 0xaea081),
    ] {
        let half = size * 0.5 + extra;
        let edge = |i: i32| {
            let v = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8);
            p + v * half / (v.x.powi(4) + v.y.powi(4)).powf(0.25)
        };
        for i in 0..16 {
            let (a, b) = (edge(i), edge(i + 1));
            site.earth([p, a, a.midpoint(b), b], lift, ink);
        }
    }
    // Alternate strips of autumn buckwheat, dark leaves and fallow soil.
    let tones = [
        [0x8a9447, 0xb98e44, 0x667440],
        [0x586d43, 0x766354, 0x787337],
        [0xaa8342, 0x966b3e, 0x8b843e],
        [0x859e60, 0xb15b47, 0x74607a],
        [0x617241, 0x728858, 0xb29c56],
        [0x82834e, 0x989047, 0x637d4c],
    ];
    let radius = size.y * 0.58;
    for j in 0..5 {
        let seed = hash(j, 23);
        let lo = -(6 + (seed % 6) as i32);
        let hi = 5 + (seed % 9) as i32;
        let anchor = |i: i32, offset: f32| {
            let t = i as f32;
            let undulation = (t * 0.39 + id as f32).sin() * 11. + t * t * (0.16 + id as f32 * 0.04);
            p + axis * (radius + 18. + j as f32 * 30. + offset + undulation) + along * (t * 20.)
        };
        for i in lo..hi {
            let key = hash(i, j);
            let a = anchor(i, 0.);
            let b = anchor(i + 1, 0.);
            if !site.clear(a, 19.) || !site.clear(b, 19.) {
                continue;
            }
            let w = 9. + 3.5 * byte(seed, 0) + byte(key, 2);
            let bed = |x: f32, y: f32| [a + axis * x, b + axis * x, b + axis * y, a + axis * y];
            let ink = tones[id][j as usize % 3];
            site.earth(bed(-w, w), 0.083, tint(ink, 0.94 + byte(key, 1) * 0.12));
            for k in -2..=2 {
                let d = k as f32 * w * 0.39;
                site.earth(
                    bed(d, d + 1.8),
                    0.097,
                    tint(ink, if j % 2 == 0 { 1.16 } else { 0.82 }),
                );
            }
            if j % 2 == 0 && i % 5 != 1 {
                let l = site.foot(a - axis * w);
                let r = site.foot(b - axis * w);
                let u = Vec3::Y * 2.25 * U;
                let n = point(axis, 0.) * 1.95 * U;
                site.geo.land.quad(l, r, r + u, l + u, 0x75664e);
                site.geo.land.quad(l + u, r + u, r + u + n, l + u + n, PALE);
            }
            if i == lo || i == hi - 1 || j == 4 && byte(key, 0) < 0.57 {
                for n in 0..3 {
                    let at = a + along * (n as f32 * 8.) + axis * (byte(hash(i, n), 2) * 17. - 8.);
                    site.grove_tree(at, 11. + 11. * byte(hash(i, n), 0), n == 0);
                }
            }
        }
    }

    // Plant the approach as a walk. Interrupt the formal spacing where
    // the outer courtyards taper into the surrounding fields.
    for s in [-1., 1.] {
        let len = p.distance(near);
        let count = (len / 15.) as i32;
        for k in 3..count {
            let q = p - axis * (k as f32 * 15.) + along * (s * 14.);
            if site.clear(q, 9.) && q.distance(p) > size.y * 0.58 {
                site.grove_tree(q, 17. + 3. * s, true);
                if k == count - 2 {
                    brazier(site, q - along * 6. * s)
                }
            }
        }
        let flank = along * s * (size.x * 0.58 + 17.);
        for k in -4i32..=4 {
            let q = p + flank + axis * (k as f32 * 12.);
            let key = hash(k, s as i32);
            if !site.clear(q, 12.) {
                continue;
            }
            if s < 0. || k.abs() > 2 {
                site.grove_tree(
                    q + along * byte(key, 2) * 6.,
                    11. + byte(key, 0) * 9.,
                    k % 3 == 0,
                );
            } else {
                let root = site.foot(q);
                let fabric = [RUBY, LINEN, VERDIGRIS, BRASS, LINEN][(k + 2) as usize];
                let pt = |x: f32, z: f32, h: f32| root + point(along * x + axis * z, h) * U;
                for side in [-1., 1.] {
                    for end in [-1., 1.] {
                        site.geo.land.taper(
                            pt(side * 6., end * 4., -3.),
                            0.47 * U,
                            0.3 * U,
                            9. * U,
                            4,
                            WOOD,
                        );
                    }
                    for i in -2..2 {
                        let a = i as f32 * 2.6;
                        let b = a + 2.6;
                        site.geo.land.quad(
                            pt(0., a, 9.),
                            pt(side * 7., a, 6.),
                            pt(side * 7., b, 6.),
                            pt(0., b, 9.),
                            if i % 2 == 0 { fabric } else { LINEN },
                        );
                    }
                }
                site.geo
                    .land
                    .block(root + Vec3::Y * U, vec3(6., 3., 5.) * U, WOOD);
                site.geo
                    .fire
                    .block(pt(-5., 0., 5.), Vec3::splat(U), 0xffb544);
            }
        }
        let q = p + flank;
        if site.clear(q, 28.) {
            site.strip(q - axis * 32., q + axis * 32., 19., 0.132, ASH);
            site.strip(p, q, 6., 0.141, ASH);
        }
    }
}
