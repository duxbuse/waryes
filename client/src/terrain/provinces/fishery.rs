//! The West Landing. Light on the breakwater marks the near end of the
//! approach, with the taller rear light inland at the fish auction.
use super::*;

pub(super) fn draw(site: &mut Site<'_>) {
    let shore = vec2(-1250., 5440.);
    // Willow belts edge the wet ground. Leave sightlines along the slip
    // and keep the main loading strip clear for the auction truck.
    for (x, z, len) in [
        (-1270., 5343., 13),
        (-1260., 5526., 7),
        (-1150., 5547., 12),
        (-1006., 5285., 4),
    ] {
        for i in 0..len {
            let q = vec2(x + i as f32 * 12., z);
            let hash = woods::pattern(q.as_ivec2());
            let foot = q + Vec2::Y * (woods::byte(hash, 0) * 19. - 9.);
            if !site.clear(foot, 12.) {
                continue;
            }
            if woods::byte(hash, 1) > 0.22 {
                site.grove_tree(foot, 10. + woods::byte(hash, 2) * 11., false);
            }
            for j in 0..3 {
                let p = foot + vec2(j as f32 * 4., -6.);
                let key = woods::pattern(p.round().as_ivec2());
                site.board.thicket(&mut site.geo.land, p * U, 3.4 * U, key);
            }
        }
    }
    for i in 0..16 {
        let p = vec2(-970., 5234. + i as f32 * 12.);
        let side = if i % 2 == 0 { 1. } else { -1. };
        let q = p + Vec2::X * side * 12.;
        if !site.clear(q, 4.) {
            continue;
        }
        let base = site.foot(q);
        site.geo
            .land
            .block(base + Vec3::Y * 1.9 * U, vec3(1.2, 4.3, 1.2) * U, WOOD);
        site.geo
            .land
            .block(base + Vec3::Y * 4.3 * U, vec3(1.4, 1.3, 1.4) * U, LINEN);
    }
    site.framed_pad(
        vec2(-1168., 5440.),
        vec2(226., 130.),
        4.,
        0x746758,
        0x907e66,
    );
    for [a, b] in [
        [shore, vec2(-971., 5440.)],
        [vec2(-971., 5440.), vec2(-971., 5200.)],
    ] {
        site.strip(a, b, 16., 0.161, 0xa08a70);
        let n = (b - a).normalize().perp() * 2.9;
        for v in [n, -n] {
            site.strip(a + v, b + v, 1.3, 0.176, 0x715e4c)
        }
    }
    for (x, roof, n) in [
        (-1240., 0x48787a, 48.),
        (-1170., RUBY, 63.),
        (-1087., 0x52667a, 40.),
    ] {
        site.shed(vec2(x, 5398.), n, roof);
    }
    site.van(vec2(-1238., 5440.), vec2(-979., 5440.), 0x518e92);
    site.flag(vec2(-1252., 5460.), 23., 0x286674);
    for (x, z) in [
        (-1220., 5422.),
        (-1236., 5418.),
        (-1195., 5399.),
        (-1092., 5471.),
        (-73., 5164.),
        (-123., 5166.),
        (182., 5305.),
        (372., 5160.),
        (-244., 5163.),
    ] {
        let root = site.foot(vec2(x, z));
        for i in 0..5 {
            let a = root + vec3((i % 3) as f32 * 4.2, 1.1 + 1.75 * (i / 3) as f32, 0.) * U;
            site.geo.land.block(
                a,
                vec3(3.8, 1.8, 6.) * U,
                if i % 2 == 1 { 0x509791 } else { BRASS },
            );
            site.geo
                .land
                .block(a + Vec3::Y * 0.9 * U, vec3(3., 0.12, 5.5) * U, 0xb2c8c5);
        }
    }
    // Slung lengths of net and floats along the net sheds.
    for row in 0..4 {
        let p = site.foot(vec2(-1240., 5465. + row as f32 * 11.));
        for i in 0..=4 {
            let post = p + Vec3::X * (24. * i as f32 * U);
            site.geo
                .land
                .taper(post, 0.7 * U, 0.45 * U, 8. * U, 5, WOOD);
            if i == 4 {
                break;
            }
            for j in 0..5 {
                let edge = |k: i32, h: f32| {
                    let t = k as f32 * 0.2;
                    post + vec3(24. * t, h - 6. * t * (1. - t), 0.) * U
                };
                site.geo.land.quad(
                    edge(j, 2.),
                    edge(j, 7.),
                    edge(j + 1, 7.),
                    edge(j + 1, 2.),
                    if row % 2 == 0 { 0x597273 } else { 0x344e56 },
                );
                site.geo.land.block(
                    edge(j, 7.),
                    Vec3::splat(1.5 * U),
                    if j % 2 == 0 { RUBY } else { LINEN },
                );
            }
        }
    }
    for (x, z, w, d) in [
        (-1350., 5440., 180., 26.),
        (-1436., 5440., 24., 207.),
        (-1470., 5510., 82., 23.),
        (-1362., 5375., 135., 14.),
        (-1328., 5470., 16., 70.),
    ] {
        let p = vec3(x, 1., z);
        let land = &mut site.geo.land;
        land.block(p * U, vec3(w, 4., d) * U, WOOD);
        let (along, across, length, width) = if w > d {
            (Vec3::X, Vec3::Z, w, d)
        } else {
            (Vec3::Z, Vec3::X, d, w)
        };
        let n = (length / 4.) as i32;
        let step = length / n as f32;
        for i in 0..n {
            let q = p + along * ((i as f32 + 0.5) * step - length * 0.5);
            land.block(
                (q + Vec3::Y * 2.1) * U,
                (along * (step - 0.25) + across * width + Vec3::Y * 0.6) * U,
                tint(0xac8867, 0.95 + 0.05 * (i % 3) as f32),
            );
            if i % 4 == 0 {
                for s in [-1., 1.] {
                    let post = q + across * s * width * 0.46;
                    land.block((post - Vec3::Y) * U, vec3(2.9, 9., 2.9) * U, IRON);
                    land.block((post + Vec3::Y * 4.) * U, vec3(3., 1.8, 3.) * U, BRASS);
                }
            }
        }
    }
    // Shore range light on the head of the breakwater.
    let root = vec3(-1495., 3., 5510.) * U;
    for (y, r, b, h, c) in [
        (0., 10., 10., 3., IRON),
        (3., 8., 6., 12., LINEN),
        (15., 6., 4.8, 8., RUBY),
        (23., 4.8, 4., 7., LINEN),
        (30., 7., 7., 2., IRON),
        (38., 6., 0., 5., RUBY),
    ] {
        site.geo
            .land
            .taper(root + Vec3::Y * y * U, r * U, b * U, h * U, 12, c);
    }
    site.geo.fire.taper(
        root + Vec3::Y * 32. * U,
        3.8 * U,
        3.8 * U,
        6. * U,
        10,
        0xffc565,
    );

    for (x, z, col, s) in [
        (-1466., 5400., RUBY, 1.),
        (-1466., 5463., 0x235872, -1.),
        (-1407., 5489., 0x4f8771, 1.),
        (-1357., 5408., 0x284062, -1.),
        (-1358., 5480., 0x9b5824, -1.),
    ] {
        let mut boat = Batch::default();
        let root = vec3(x, 0., z) * U;
        let p = |a, b, c: f32| root + vec3(a, b, c * s) * U;
        let edge = [
            (-9., -24.),
            (-10., 11.),
            (-6., 22.),
            (0., 27.),
            (6., 22.),
            (10., 11.),
            (9., -24.),
        ];
        for i in 0..edge.len() {
            let (a, b) = edge[i];
            let (c, d) = edge[(i + 1) % edge.len()];
            boat.quad(
                p(a * 0.7, -3., b * 0.8),
                p(a, 4., b),
                p(c, 4., d),
                p(c * 0.7, -3., d * 0.8),
                col,
            );
            boat.tri(p(a, 4., b), p(c, 4., d), p(0., 4., 0.), 0xb18a5d);
        }
        for (h, d, w, l, y, k) in [
            (6., -9., 14., 14., 5., LINEN),
            (9., -9., 13., 14., 2., IRON),
            (10., -9., 15., 15., 1.2, col),
            (11., 8., 1., 1., 15., IRON),
            (15., 8., 16., 1., 1., LINEN),
        ] {
            boat.block(p(0., h, d), vec3(w, y, l) * U, k);
        }
        for side in [-1., 1.] {
            boat.taper(p(side * 4., 4., 11.), 3. * U, 3. * U, 3.5 * U, 7, 0x426364)
        }
        moor(site.geo, boat, root);
    }
}
