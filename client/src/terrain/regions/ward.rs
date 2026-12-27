use super::*;

// Keep incidental paddocks off the courts, shed yards and quays.
pub(super) fn prepared(p: Vec2) -> bool {
    let x = p.x.abs();
    let z = p.y;
    (p.abs().max_element() < 710.)
        || (x > 9520. && z.abs().min((z.abs() - 4800.).abs()) < 240.)
        || (x < 82. && (z + 4800.).abs() < 215.)
        || ((-280.0..220.0).contains(&p.x) && (4600.0..4820.0).contains(&z))
        || ((x - 6550.).abs() < 168. && (z - p.x.signum() * 4800.).abs() < 180.)
        || ((7780.0..9050.0).contains(&z) && (x < 540. || (x - 4400.).abs() < 285.))
}

pub(super) fn draw(art: &mut Inlay<'_>) {
    cathedral(art);
    market(art);
    exchanges(art);
    waterfront(art);
    gate_yards(art);
    approaches(art);
    banks(art);
}

// Continuous edge courses and occasional patched flags carry the same
// paving from the foot of the hill up to the church steps.
fn promenade(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, stone: u32) {
    let along = (b - a).normalize();
    let side = along.perp();
    art.strip(a, b, width + 8., 0.065, 0x5a544b);
    art.strip(a, b, width, 0.078, stone);
    for sign in [-1., 1.] {
        let d = side * (sign * (width * 0.5 - 3.));
        art.strip(a + d, b + d, 3., 0.104, 0xbba78b);
    }
    let length = a.distance(b);
    let n = (length / 18.).ceil() as usize;
    for k in 1..n {
        let p = a.lerp(b, k as f32 / n as f32);
        let seam = side * (width * 0.5 - 6.);
        art.strip(p - seam, p + seam, 0.7, 0.105, 0x716351);
        if k % 5 == 2 {
            let bias = if k.is_multiple_of(2) { 1. } else { -1. };
            let centre = p + side * bias * width * 0.19 + along * 6.;
            art.strip(
                centre - along * 4.,
                centre + along * 4.,
                width * 0.21,
                0.105,
                tint(stone, 0.86),
            );
        }
    }
}

fn cathedral(art: &mut Inlay<'_>) {
    // Keep the hill asymmetric. The broad processional stair descends
    // southeast from The Cloister, ending at a chamfered public square.
    let edge = [
        (-196., -171.),
        (98., -171.),
        (154., -115.),
        (154., 86.),
        (118., 122.),
        (-141., 122.),
        (-196., 67.),
        (-196., -171.),
    ]
    .map(|(x, z)| vec2(x, z));
    let centre = vec2(-21., -24.);
    for &[a, b] in edge.array_windows() {
        let [c, d] = [a, b].map(|p| p.lerp(centre, 0.057));
        let [e, f] = [a, b].map(|p| p.lerp(centre, 0.085));
        art.quad([a, b, d, c], 0.114, 0x685a52);
        art.quad([c, d, f, e], 0.114, 0xe0c596);
        art.quad([e, f, centre, centre], 0.114, 0xb4a288);
    }
    // Long flags laid in staggered courses around the existing crossroads.
    for j in -5i32..=3 {
        for i in -6i32..=4 {
            let patch = vec2(i as f32 * 24. + (j & 1) as f32 * 12., j as f32 * 24.);
            let age = woods::byte(woods::pattern(ivec2(i, j)), 1);
            art.rect(patch, vec2(23., 23.), 0.124, mix(0xb39d82, 0xd9c5a1, age));
        }
    }
    // A wheel of alternating slate and limestone kites at the foot of the
    // steps. Keep it off centre so the two through roads miss the design.
    let rose = vec2(-97., -78.);
    let ray = |n: usize| Vec2::from_angle(std::f32::consts::TAU * n as f32 / 24.);
    for i in 0..24 {
        let edge = |n: usize, r: f32| rose + ray(n) * r;
        let petal = |n: usize| edge(n, if n.is_multiple_of(2) { 51. } else { 23. });
        let [a, b] = [petal(i), petal(i + 1)];
        let [c, d] = [edge(i, 53.), edge(i + 1, 53.)];
        let face = if i.is_multiple_of(2) {
            0x618075
        } else {
            0x445252
        };
        for (corners, colour) in [
            ([rose, rose, edge(i + 1, 11.), edge(i, 11.)], 0xb77343),
            ([edge(i, 11.), edge(i + 1, 11.), b, a], face),
            ([a, b, d, c], 0xe0c698),
            ([c, d, edge(i + 1, 59.), edge(i, 59.)], 0x635246),
        ] {
            art.quad(corners, 0.135, colour);
        }
    }
    let start = vec2(-528., -527.);
    let end = vec2(-140., -139.);
    promenade(art, start, end, 110., 0x97806a);
    // Broad landings interrupt the steps. Gardens occupy the outer ledges.
    let axis = (end - start).normalize();
    for sign in [-1., 1.] {
        let side = axis.perp() * sign;
        for (offset, w, ink) in [
            (72., 19., 0x696b48),
            (58., 9., 0x51463e),
            (52., 4., 0xddbc86),
        ] {
            art.strip(start + side * offset, end + side * offset, w, 0.109, ink);
        }
    }
    for (n, t) in [0.27, 0.49, 0.71].into_iter().enumerate() {
        let p = start.lerp(end, t);
        let rim = axis.perp() * (63. - n as f32 * 3.);
        for (offset, colour, width) in [
            (-23., 0x615348, 6.),
            (0., 0xcbb998, 41.),
            (23., 0x8f7d69, 5.),
        ] {
            let at = p + axis * offset;
            art.strip(at - rim, at + rim, width, 0.114, colour);
        }
        for step in 0..14 {
            let at = p + axis * (30. + step as f32 * 4.);
            art.strip(at - rim * 0.78, at + rim * 0.78, 2., 0.114, 0xbcaa8c);
        }
    }
    // Retaining courses wrap around the brow, following the western
    // slope, with breaks where the avenues climb through the gardens.
    for (k, (x, z, r, s)) in [
        (-565., -46., 280., 169.),
        (-570., -31., 347., 191.),
        (-424., 270., 248., 103.),
    ]
    .into_iter()
    .enumerate()
    {
        let at = |a: f32, inset: f32| vec2(x + a.cos() * (r - inset), z + a.sin() * (s - inset));
        for j in -7..8 {
            if j == 2 || (k < 2 && j == 1) {
                continue;
            }
            let t = j as f32 * 0.133;
            let section = |l, h| [at(t, l), at(t + 0.133, l), at(t + 0.133, h), at(t, h)];
            art.quad(section(0., 7.), 0.061, 0x645348);
            art.quad(section(7., 12.), 0.061, 0xb4a08b);
            art.quad(
                section(12., 29.),
                0.061,
                if k == 0 { 0x6c734a } else { 0x73704c },
            );
        }
    }
    // A less formal east walk from the square to the Barbican and two
    // short courts along the southern avenue, next to the other parishes.
    for (a, b, w) in [
        ((133., -91.), (318., -187.), 36.),
        ((318., -187.), (517., -481.), 28.),
        ((27., 114.), (80., 596.), 35.),
        ((60., 600.), (466., 600.), 41.),
        ((-360., -171.), (-300., -296.), 20.),
        ((-335., 104.), (-244., 198.), 17.),
        ((-287., 348.), (-520., 499.), 19.),
        ((-599., 217.), (-599., 459.), 51.),
        ((-490., 600.), (66., 600.), 27.),
    ] {
        promenade(art, vec2(a.0, a.1), vec2(b.0, b.1), w, 0x978773);
    }
    // Bellhaven's apothecary gardens descend the eastern face. Paths
    // between the beds follow the contour round to the southern avenue.
    for (radius, sweep) in [(243., 15), (322., 18), (402., 14)] {
        let at = |k: i32, r: f32| {
            let angle = 1.442 - 0.069 * k as f32;
            vec2(19., 34.) + Vec2::from_angle(angle) * vec2(1., 1.18) * (radius + r)
        };
        for i in 0..sweep {
            let mut course = |lo, hi, ink| {
                art.quad(
                    [at(i, lo), at(i + 1, lo), at(i + 1, hi), at(i, hi)],
                    0.071,
                    ink,
                );
            };
            course(-16., -11., 0x66574b);
            course(-11., 0., 0xb19d80);
            let herbs = [0x556243, 0x737445, 0x626e44, 0x766e43];
            let foliage = herbs[(i / 5) as usize % herbs.len()];
            if i % 5 == 4 {
                course(0., 35., 0x958567);
            } else {
                course(0., 35., foliage);
            }
            course(35., 41., 0x54483d);
        }
    }
}

// Rail-served apron with offset repair panels, runoff channels, crane
// tracks and worn cargo bays. The central berth is wider than the sidings.
fn waterfront(art: &mut Inlay<'_>) {
    for (x, half, top, slab, paint) in [
        (0., 359., 7950., 0x797775, 0xcba759),
        (-4400., 191., 7745., 0x565355, 0xb47c49),
        (4400., 165., 7710., 0x989991, 0xd2caab),
    ] {
        let slip = x == 0.;
        let y = 8910.;
        let run = |offset: f32, z: f32| vec2(x + offset, z);
        // Fan out into turning space behind the berth.
        let shoulder = half * 0.75;
        art.quad(
            [
                run(-shoulder, top - 94.),
                run(shoulder, top - 94.),
                run(half, top + 142.),
                run(-half, top + 142.),
            ],
            0.061,
            tint(slab, 0.84),
        );
        art.strip(run(0., top), run(0., y), 2. * half, 0.068, tint(slab, 0.68));
        let cols = if slip { 8 } else { 4 };
        let rows = if slip { 12 } else { 15 };
        let w = (half * 2. - 12.) / cols as f32;
        let h = (y - top - 5.) / rows as f32;
        for i in 0..cols {
            for j in 0..rows {
                let seed = woods::pattern(ivec2(i, j + x as i32));
                let c = run(w * (i as f32 + 0.5) - half + 6., top + h * (j as f32 + 0.5));
                art.rect(
                    c,
                    vec2(w - 1.3, h - 1.4),
                    0.079,
                    tint(slab, 0.89 + woods::byte(seed, 1) * 0.16),
                );
                if woods::byte(seed, 2) > 0.73 {
                    let offset = vec2((woods::byte(seed, 3) - 0.5) * w * 0.57, 0.);
                    art.rect(
                        c + offset,
                        vec2(0.29 * w, 0.64 * h),
                        0.086,
                        tint(slab, 0.82),
                    );
                }
            }
        }
        // The rail crosses the apron at z=8320. End the crane tracks
        // clear of it. All of these surfaces lie beneath the working rail.
        let track = if slip { 125. } else { half * 0.63 };
        let loading = if slip { 8370. } else { 7970. };
        for sign in [-1., 1.] {
            let a = run(track * sign, loading);
            let b = run(track * sign, y - 20.);
            art.strip(a, b, 16., 0.104, 0x494446);
            art.strip(a, b, 5., 0.114, 0x918879);
            let edge = Vec2::X * (14. * sign);
            art.strip(a + edge, b + edge, 2.5, 0.104, paint);
            let far = run((half - 28.) * sign, y - 35.);
            let near = run((half - 28.) * sign, loading);
            art.strip(near, far, 3., 0.114, 0x514f4a);
            for j in 0..6 {
                let d = (j as f32 + 0.3) / 6.;
                let p = near.lerp(far, d);
                art.strip(
                    p,
                    p - Vec2::X * sign * (half - 48. - track),
                    3.5,
                    0.126,
                    paint,
                );
            }
        }
        art.strip(
            run(-half, y - 17.),
            run(half, y - 17.),
            19.,
            0.126,
            0x4e5354,
        );
        // Blackened stock bays at Port Cinder. Saltquay has drying pans
        // with a pale crust collecting against the lower lip.
        if !slip {
            let coal = x < 0.;
            let mut z = 7990.;
            for length in [127., 216., 155., 203.] {
                let width = if coal { 142. } else { 73. };
                let offset = if coal { -51. } else { 42. };
                let centre = run(offset * 0.5, z + length * 0.5);
                let shade = if coal { 0x393435 } else { 0xbfb498 };
                art.rect(centre, vec2(width, length), 0.095, tint(shade, 0.74));
                art.rect(centre, vec2(width - 10., length - 12.), 0.106, shade);
                for i in 1..5 {
                    let d = z + i as f32 * length * 0.19;
                    let streak = if coal { 0x4e4039 } else { 0xddd1ac };
                    art.strip(
                        run((offset - width) * 0.5 + 11., d),
                        run((offset + width) * 0.5 - 9., d + offset * 0.12),
                        6.,
                        0.117,
                        streak,
                    );
                }
                z += length + if coal { 29. } else { 49. };
            }
        }
    }
    // Flanking loading pockets step out from the main apron. Paler salt
    // deposits show through the swept asphalt between the worn tyre runs.
    for sign in [-1., 1.] {
        let side = |x: f32, z| vec2(x * sign, z);
        // A few emptied plate racks leave a lighter patch between the
        // gantry rails and the curb. Leave alternate bays open to the quay.
        for (bay, plates, rust) in [(0, 4, 0x6d4a3a), (2, 3, 0x605552), (4, 5, 0x92583d)] {
            let index = if sign > 0. { 4 - bay } else { bay + 1 };
            if index == 2 {
                continue;
            }
            let z = 8436. + index as f32 * 84.;
            let rack = side(if sign > 0. { 203. } else { 257. }, z);
            art.rect(rack, vec2(116., 57.), 0.093, 0x494448);
            art.rect(rack, vec2(109., 51.), 0.102, 0x997a57);
            for i in 0..plates {
                let p = rack + vec2(sign * (i as f32 * 21. - 42.), 0.);
                art.rect(p, vec2(18., 46.), 0.111, rust);
                art.rect(p + Vec2::X * 6., vec2(2.5, 46.), 0.121, 0xaf8d72);
            }
        }
        let z = if sign < 0. { 8180. } else { 8590. };
        art.quad(
            [
                side(355., z - 120.),
                side(456., z - 105.),
                side(456., z + 148.),
                side(355., z + 210.),
            ],
            0.062,
            0x575452,
        );
        for i in 0..4 {
            let p = side(405., z - 70. + i as f32 * 54.);
            art.rect(
                p,
                vec2(84., 50.),
                0.074,
                if i == 1 { 0x857f77 } else { 0x6e6b69 },
            );
        }
        for x in [81., 107., 264., 287.] {
            art.strip(side(x, 8031.), side(x - 15., 8298.), 7., 0.095, 0x5f5d59);
        }
        let rail = side(317., 8052.);
        art.strip(rail, side(317., 8260.), 4., 0.11, 0xf1c98b);
        for i in 0..5 {
            let z = 8052. + i as f32 * 52.;
            art.strip(side(317., z), side(183., z - 12.), 3., 0.113, 0xdcb364);
            if i < 4 && ((i % 3 == 1) == (sign > 0.)) {
                let p = side(238., z + 17.);
                art.rect(p, vec2(81., 23.), 0.105, 0x574f4b);
                art.rect(
                    p,
                    vec2(73., 14.),
                    0.12,
                    if sign < 0. { 0x93614c } else { 0x8d876f },
                );
            }
        }
        art.strip(side(36., 8300.), side(330., 8300.), 9., 0.118, 0x554e49);
    }
    // Recessed dry berth, tapered head, masonry shoulders, tide marks
    // and the narrow keel blocks down the middle of the floor.
    for (j, (w, c)) in [
        (102., 0xc4ac80),
        (96., 0x595354),
        (82., 0x988979),
        (74., 0x524f50),
        (62., 0x6c6c66),
    ]
    .into_iter()
    .enumerate()
    {
        let z = 8390. + j as f32 * 8.;
        let lift = 0.093 + j as f32 * 0.008;
        art.quad(
            [
                vec2(-w * 0.48, z),
                vec2(w * 0.48, z),
                vec2(w, 8500.),
                vec2(-w, 8500.),
            ],
            lift,
            c,
        );
        art.strip(vec2(0., 8500.), vec2(0., 8891.), w * 2., lift, c);
    }
    // Follow the real beach in short sections so the tide stain meets
    // the shingle along the mouth and the adjacent crane platforms.
    let board = art.board;
    for i in -30..30 {
        let x = i as f32 * 12.;
        let edge = |x: f32| {
            let p = vec2(x, 8890.);
            p + Vec2::Y * (board.shore(p / METRES) * METRES - 20.).max(1.)
        };
        let [a, b] = [edge(x), edge(x + 12.)];
        let c = match (x + 6.).abs() {
            d if d < 64. => 0x424945,
            d if d < 88. => 0x756f61,
            d if d < 107. => 0x544f47,
            _ => 0x676562,
        };
        art.quad(
            [vec2(x, 8890.), vec2(x + 12., 8890.), b, a],
            0.134,
            tint(c, 1. + 0.21 * grain::pigment(a / 520., 16, 16)),
        );
    }
    for i in 0..18 {
        let z = 8456. + i as f32 * 24.;
        art.rect(vec2(0., z), vec2(20., 10.), 0.134, 0x4f423c);
        for x in [-43., 43.] {
            art.rect(
                vec2(x, z),
                vec2(8., 22.),
                0.134,
                if i < 12 { 0x857b69 } else { 0x484f4c },
            );
        }
    }
}

// The northern stalls face the orchards across the Market crossroads.
// Leave both highway lanes free. The long auction floor and the shorter
// scales yard share a brick curb but use different paving and repairs.
fn market(art: &mut Inlay<'_>) {
    let junction = vec2(0., 4800.);
    for (sign, length, depth, stone) in [(-1., 219., 157., 0x987461), (1., 158., 121., 0x9e896a)] {
        let at = |x: f32, y: f32| junction + vec2(x * sign, -y);
        let outline = [
            at(0., 0.),
            at(length + 68., 0.),
            at(length, 38.),
            at(length, depth - 30.),
            at(length - 38., depth),
            at(34., depth),
            at(0., depth + 20.),
            junction,
        ];
        let centre = at(length * 0.5, depth * 0.5);
        for &[a, b] in outline.array_windows() {
            let [c, d] = [a, b].map(|p| p.lerp(centre, 0.08));
            art.quad([a, b, d, c], 0.066, 0x684933);
            art.quad([c, d, centre, centre], 0.066, stone);
            art.strip(c, d, 3., 0.082, 0xd7b584);
        }
        let rows = if sign < 0. { 3 } else { 2 };
        for j in 0..rows {
            let v = 33. + j as f32 * 42.;
            let left = 30. + j as f32 * 5.;
            let right = length - 23. - j as f32 * 3.;
            art.strip(at(left, v), at(right, v), 26., 0.086, 0x6e5346);
            let count = if sign < 0. { 7 } else { 4 };
            let step = (right - left) / count as f32;
            for i in 0..count {
                let seed = woods::pattern(ivec2(sign as i32 * (i + 1), j));
                let p = at(left + (i as f32 + 0.5) * step, v);
                let slab = mix(0x956048, 0xb99767, woods::byte(seed, 1));
                art.rect(p, vec2(step - 2., 22.), 0.096, slab);
                if woods::byte(seed, 2) > 0.6 {
                    let worn = if sign > 0. { 0x516155 } else { 0x833f30 };
                    art.rect(p, vec2(step - 5., 13.), 0.108, worn);
                    art.rect(p - Vec2::Y * 4., vec2(step - 5., 2.), 0.119, 0xcbb48a);
                }
            }
        }
    }
}

// Gilt-edged paving marks the meeting of the two exchange streets.
// The outer works have chamfered loading terraces facing the same route.
fn exchanges(art: &mut Inlay<'_>) {
    let bourse = vec2(0., -4800.);
    for sign in [-1., 1.] {
        let tip = bourse + Vec2::Y * sign * 210.;
        let side = Vec2::X * 65.;
        art.quad([bourse - side, bourse + side, tip, tip], 0.065, 0x655b51);
        art.strip(bourse - side, tip, 5., 0.077, 0xb49663);
        art.strip(bourse + side, tip, 5., 0.077, 0xb49663);
        for i in 0..5 {
            let centre = bourse.lerp(tip, i as f32 * 0.17 + 0.09);
            let reach = side * (0.78 - i as f32 * 0.16);
            art.strip(centre - reach, centre + reach, 24., 0.094, 0x998775);
        }
        let works = sign < 0.;
        let at = |u: f32, v: f32| vec2(6400. + u, 4800. - v) * sign;
        let (pad, lip) = if works {
            (0x70584d, 0xaf8157)
        } else {
            (0x5b5853, 0xc2a771)
        };
        art.quad(
            [at(0., 0.), at(310., 0.), at(266., 133.), at(59., 168.)],
            0.065,
            pad,
        );
        art.strip(at(63., 161.), at(261., 128.), 5., 0.078, lip);
        for i in 0..5 {
            let x = 66. + i as f32 * 44.;
            let end = 134. - i as f32 * 7.;
            art.strip(at(x, 29.), at(x, end), 33., 0.078, tint(pad, 0.73));
            if works {
                for v in [51., 74., 97.] {
                    let p = at(x, v);
                    art.rect(
                        p,
                        vec2(28., 17.),
                        0.091,
                        mix(0x487371, 0xa5977b, i as f32 * 0.18),
                    );
                }
            } else {
                art.strip(at(x - 16., 29.), at(x - 16., end), 3., 0.091, lip);
                art.strip(at(x - 16., end), at(x + 15., end), 3., 0.091, lip);
            }
        }
    }
}

// The apron runs back as far as the first cross lane between the sheds.
// On the upper and lower routes the lay-by is on the side opposite the
// branch road. Paired rail marks distinguish the works from the salt yards.
fn gate_yards(art: &mut Inlay<'_>) {
    let board = art.board;
    let unit = METRES / board.scale;
    for gate in board.map.entries.iter().flatten() {
        let p = Vec2::from(*gate) * unit;
        let s = p.x.signum();
        let flank = if p.y == 0. { s } else { -p.y.signum() };
        let at = |d: f32, w: f32| p + vec2(-s * d, flank * w);
        let (base, stripe, length) = if p.y == 0. {
            (0x665e51, 0xc5ad84, 120.)
        } else if s * p.y > 0. {
            (0x64524a, 0xbc8446, 251.)
        } else {
            (0x8b806d, 0xd2c29b, 188.)
        };
        let road = maps::HIGHWAY_WIDTH * unit * 0.5;
        let edges = [
            (-170. * unit, 19., 22.),
            (0., 16., 18.),
            (47., 13., 50.),
            (length, 9., 49.),
            (length + 74., 8., 13.),
            (length + 172., road, road),
        ];
        for &[(u, l, r), (v, m, n)] in edges.array_windows() {
            art.quad([at(u, -l), at(u, r), at(v, n), at(v, -m)], 0.066, base);
        }
        let right = length - 5.;
        art.strip(at(49., 45.), at(right, 45.), 3., 0.078, stripe);
        if s * p.y > 0. {
            for w in [26., 33.] {
                art.strip(at(46., w), at(length + 18., w), 4., 0.082, 0x493e38);
                art.strip(at(46., w), at(length + 18., w), 1.4, 0.099, 0x988b7c);
            }
        } else {
            for k in 0..=((right - 55.) / 21.) as usize {
                let x = 55. + k as f32 * 21.;
                art.strip(at(x, 44.), at(x - 7., 20.), 1.8, 0.085, stripe);
            }
        }
    }
}

// The undergrowth renders above the gravel but below the lane itself.
// Pull the outer edges into the paved width away from the town gates so
// the trim disappears under the road before it reaches the trees.
fn verge(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, ink: u32) {
    let length = a.distance(b);
    let axis = (b - a).normalize();
    let lateral = axis.perp();
    let paved = maps::LOCAL_WIDTH * METRES / art.board.scale * 0.5;
    let reach = (length * 0.45).min(120.);
    let half = width * 0.5;
    for (end, dir) in [(a, axis), (b, -axis)] {
        let at = |d: f32, w: f32| end + dir * d + lateral * w;
        let edge = [(0., half), (reach * 0.38, half * 0.76), (reach, paved)];
        for &[(s, x), (t, y)] in edge.array_windows() {
            art.quad([at(s, -x), at(s, x), at(t, y), at(t, -y)], 0.077, ink);
        }
    }
}

// Keep the connections on the actual surveyed streets and tracks. The
// loading surfaces stop at the abutments, beneath the rail and road decks.
fn approaches(art: &mut Inlay<'_>) {
    let b = art.board;
    let metres = METRES / b.scale;
    for &[a, b] in &b.map.secondary_roads {
        let [a, b] = [a, b].map(|p| Vec2::from(p) * metres);
        let p = a.midpoint(b);
        let (width, ink) = match (p.x, p.y) {
            (x, z) if x < -6700. && z > 1000. => (24., 0x896044), // brickworks
            (x, z) if x > 7000. && z < -1800. => (19., 0x796550),
            (x, z) if x.abs() < 1200. && (2700.0..4300.0).contains(&z) => (28., 0x9c7960),
            (x, z) if x.abs() < 1200. && z < -2800. => {
                (26., if x < 0. { 0x777059 } else { 0x665e62 })
            }
            (x, z) if x.abs() > 4000. && z.abs() > 3800. => (21., 0x67574e),
            _ => continue,
        };
        verge(art, a, b, width, ink);
    }
    for path in b.map.railway().paths() {
        for &[a, b] in path.array_windows() {
            let [a, b] = [a, b].map(|v| v * metres);
            let p = a.midpoint(b);
            let soot = if p.x > 0. { 0x534341 } else { 0x514b46 };
            art.strip(a, b, 30., 0.087, soot);
        }
    }
    for stop in &b.map.railway().stops {
        let [a, b] = stop.span().map(|p| p * metres);
        let ore = a.x > 0. && a.y > 4500.;
        let width = if ore { 104. } else { 68. };
        art.strip(a, b, width, 0.109, if ore { 0x795648 } else { 0x645c51 });
        let side = Vec2::Y * (width * 0.39);
        art.strip(a + side, b + side, 4., 0.126, 0xa1886f);
    }
    // A worn maintenance turnout behind Stave Dam, dressed limestone
    // and a pair of wet spillway margins at the Thread Dam works.
    for lake in b.map.reservoirs {
        let ink = match lake.name {
            "Stave Dam" => 0x756555,
            "Thread Dam" => 0x9d9a88,
            _ => continue,
        };
        let p = Vec2::from(lake.dam(METRES));
        let d = (p - Vec2::from(lake.centre(METRES))).normalize();
        art.rect(p + d * 110., vec2(344., 137.), 0.061, ink);
        for x in [-145., 145.] {
            let a = p + Vec2::X * x;
            art.strip(a, a + d * 226., 17., 0.072, 0x4f5f53);
        }
    }
    // Casting floors between Calder and High Sidings.
    for (i, x) in [5010., 5130., 5250.].into_iter().enumerate() {
        let c = vec2(x, 5525. + 35. * i as f32);
        art.rect(
            c,
            vec2(115., 234.),
            0.064,
            if i == 0 { 0x69594f } else { 0x825949 },
        );
        for y in [-91., -22., 47.] {
            art.rect(c + Vec2::Y * y, vec2(96., 4.), 0.073, 0x9e805e);
        }
    }
}

// Follow changes in the bank itself. Dark silt and rushes give way to
// mortared walls in the city and a salt-stained shingle margin at the mouth.
fn banks(art: &mut Inlay<'_>) {
    let board = art.board;
    for canal in [-1., 1.] {
        for side in [-1., 1.] {
            let line = |z: f32| {
                let bend = ((z - 6000.) / 2200.).clamp(0., 1.);
                let axis = (2200. - 600. * bend) * canal;
                let rock = vec2(axis + 420. * side, z);
                let bank = board.shore(rock / METRES) * METRES;
                vec2(rock.x + (32. - bank) * side, z)
            };
            for i in -100..80 {
                let z = i as f32 * 100.;
                let a = line(z);
                let b = line(z + 100.);
                if (a.x - b.x).abs() > 85. || board.shore(a / METRES) > 0.5 {
                    continue;
                }
                let width = |p: Vec2| 44. + 47. * grain::pigment(p / 920., 4, 4);
                let inner = vec2(side * 9., 0.);
                let ink = if z < -5260. {
                    0x54634d
                } else if z > 5300. {
                    0x827762
                } else {
                    0x746860
                };
                let shade = tint(ink, 1. + 0.23 * grain::pigment(a / 2400., 16, 16));
                art.quad([a, a + inner, b + inner, b], 0.058, tint(shade, 0.76));
                art.quad(
                    [
                        a + inner,
                        a + vec2(side * width(a), 0.),
                        b + vec2(side * width(b), 0.),
                        b + inner,
                    ],
                    0.058,
                    shade,
                );
                if z.abs() < 5200. {
                    art.strip(a + inner, b + inner, 3.5, 0.068, 0xb6a484);
                }
            }
        }
    }
}

// Use the landscape's existing colour field for soft transitions across
// the bare shoulders, the forest margin and the approaches to the parks.
pub(super) fn heath(p: Vec2, colour: u32) -> u32 {
    let (x, z) = (p.x, p.y);
    let patch = |q| grain::pigment(q / 8200., 32, 16);
    // The banks gather moisture against the canal wall. Break up the
    // long parallel margins with wide swales rather than thin speckles.
    let bend = ((z - 6000.) / 2200.).clamp(0., 1.);
    let margin = ((x.abs() - 2200. + 600. * bend).abs() - 420.).abs();
    let colour = if margin < 900. {
        let damp = patch(p) + 0.34 * patch(p * 2.4);
        let loam = mix(0x405747, 0x88694c, blend(0.5 + z / 13800. + damp));
        let seep = blend(1. - margin / 900.) * blend(0.6 + damp);
        mix(colour, loam, 0.55 * seep)
    } else {
        colour
    };
    let (centre, radius, ink) = if x < -3450. && z < -6500. {
        // Dark shoulders on the western scree reach down to Ashen Heights.
        let stone = z + 9010. + patch(p) * 600. + (x * 0.0027).sin() * 238.;
        let ledge = blend(1. - (stone / 520.).abs());
        let wash = blend((-z - 6500.) / 1850.) * blend((-x - 3450.) / 1470.);
        return mix(
            colour,
            mix(0x425446, 0x605750, ledge),
            wash * (0.33 + 0.22 * ledge),
        );
    } else if z < -7200. && x.abs() < 1700. {
        let marsh = patch(p) + 0.46 * patch(3.6 * p);
        // A shallow branched seep follows the hollow through Ember Marsh.
        let creek = (x - 350. + (z / 169.).sin() * 65. + marsh * 230.).abs();
        (
            vec2(340., -8640.),
            vec2(1580., 1460.),
            mix(0x354e4f, 0x647449, blend(0.006 * creek + marsh)),
        )
    } else if x > 2600. && z < -6740. {
        let crest = z + 9260. - (x * 0.0021).sin() * 123. + patch(p) * 450.;
        let seam = blend(1. - (crest / 340.).abs());
        let exposure = blend((-z - 6860.) / 1750.) * blend((x - 2600.) / 900.);
        return mix(
            colour,
            mix(0x756740, 0x494441, seam),
            exposure * (0.21 + 0.57 * seam),
        );
    } else if x < -6300. && z > 7150. {
        (vec2(-8550., 8450.), vec2(2180., 1400.), 0x68714b)
    } else if x > 6000. && z > 5550. {
        let wet = blend((x - 6210.) / 1700. + 0.65 * patch(p));
        (
            vec2(7800., 7220.),
            vec2(2220., 1680.),
            mix(0x385453, 0x827455, wet),
        )
    } else if x.abs() > 7400. && (z.abs() - 3250.).abs() < 1120. {
        let stand = blend(0.54 + 1.6 * patch(p));
        let coppice = if x > 0. { 0x516640 } else { 0x756341 };
        (
            vec2(x.signum() * 8710., z.signum() * 3250.),
            vec2(1290., 1100.),
            mix(0x314d42, coppice, stand),
        )
    } else if (x.abs() - 7600.).abs() < 660. && (z.abs() - 800.).abs() < 540. {
        (
            vec2(x.signum() * 7600., z.signum() * 800.),
            vec2(650., 540.),
            0x697550,
        )
    } else if x.abs() < 1500. && (z + 5570.).abs() < 760. {
        (
            vec2(x.signum() * 600., -5600.),
            vec2(710., 720.),
            if x < 0. { 0x847151 } else { 0x5c6b4c },
        )
    } else if x.abs() < 1400. && (z - 2980.).abs() < 650. {
        let woodland = blend((x - 100.) / 740. + patch(p) * 0.75);
        (
            vec2(x.signum() * 800., 3000.),
            vec2(610., 640.),
            mix(0x846347, 0x4e6143, woodland),
        )
    } else if x.abs() < 1400. && (z - 5300.).abs() < 900. {
        (
            vec2(x.signum() * 800., 5400.),
            vec2(610., 800.),
            if x < 0. { 0x6a562e } else { 0x495f40 },
        )
    } else {
        return colour;
    };
    let fade = blend(1. - ((p - centre) / radius).length_squared());
    mix(colour, ink, fade * (0.57 + 0.4 * patch(p)))
}

#[test]
fn hawker_cross_verge_narrows_before_the_wood() {
    let board = Board::new(1);
    let town = board
        .map
        .buildings
        .iter()
        .find(|town| town.name == "Hawker Cross")
        .unwrap();
    let street = town.portals()[0][1] * METRES / board.scale;
    let mut land = Batch::default();
    approaches(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let margin = |x: std::ops::Range<f32>| {
        land.points
            .iter()
            .map(|&v| Vec3::from(v).xz() * METRES)
            .filter(|p| x.contains(&p.x) && (p.y - street).abs() < 50.)
            .map(|p| (p.y - street).abs())
            .fold(0.0f32, f32::max)
    };
    let at_trees = margin(180.0..450.0);
    assert!(margin(540.0..700.0) > 8., "missing town entrance");
    assert!(
        at_trees < 4.,
        "market verge extends {at_trees} m from the road centre at the tree line"
    );
}

#[test]
fn gate_yards_meet_their_roads_and_market_stays_clear_of_paddocks() {
    let board = Board::new(1);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let nearby = |pos: Vec2| {
        land.points
            .iter()
            .any(|&p| (Vec3::from(p).xz() * METRES).distance(pos) < 22.)
    };
    for gate in board.map.entries.iter().flatten() {
        let gate = Vec2::from(*gate) * (METRES / board.scale);
        assert!(nearby(gate), "detached approach at {gate}");
        assert!(prepared(gate), "paddocks inside the yard at {gate}");
    }
    for court in [vec2(-100., 4710.), vec2(105., 4740.)] {
        assert!(prepared(court) && nearby(court), "bare market at {court}");
    }
}

#[test]
fn decorated_routes_reach_the_cloister_and_span_both_sides_of_the_freight_line() {
    let board = Board::new(1);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for point in [
        vec2(-385., -385.),
        vec2(0., 8050.),
        vec2(0., 8520.),
        vec2(0., 8840.),
        vec2(-4400., 8730.),
        vec2(4400., 8730.),
    ] {
        assert!(prepared(point));
        assert!(
            land.points
                .iter()
                .any(|&p| (Vec3::from(p).xz() * METRES).distance(point) < 88.),
            "missing approach near {point}"
        );
    }
}
