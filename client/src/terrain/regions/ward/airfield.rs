//! The old air station below the cathedral. Keep taxi lanes and paved
//! hardstands on the same survey as Fast Move, including the south exits.
use super::*;
use maps::airfield::{
    APRONS, DISPERSAL, LENGTH, PERIMETER, RUNWAY, SERVICE, TAXI_WIDTH, TAXIWAY, THRESHOLD, WIDTH,
    taxiways,
};

const WHITE: u32 = 0xf2eed8;
const YELLOW: u32 = 0xe7b648;

pub(super) fn draw(art: &mut Inlay<'_>) {
    // The turf is cut parallel to the flight line inside the perimeter road.
    for i in 0..10 {
        let z = 1250. + i as f32 * 120.;
        let shade = mix(
            0x6d7846,
            0x80884e,
            woods::byte(woods::pattern(ivec2(i, 5)), 1),
        );
        art.rect(vec2(0., z), vec2(2. * PERIMETER - 48., 57.), 0.049, shade);
    }
    for width in [TAXI_WIDTH + 12., TAXI_WIDTH] {
        let shoulder = width > TAXI_WIDTH;
        for [a, b] in taxiways() {
            let (lift, colour) = if shoulder {
                (0.061, 0x777263)
            } else {
                (0.075, 0x55575a)
            };
            art.strip(a.into(), b.into(), width, lift, colour);
        }
    }
    for [a, b] in APRONS {
        concrete(art, a.into(), b.into());
    }
    stand_wear(art);
    stands(art);
    guides(art);
    runway(art);
}

fn concrete(art: &mut Inlay<'_>, a: Vec2, b: Vec2) {
    let span = b - a;
    art.rect(a.midpoint(b), span, 0.086, 0x55534f);
    let count = (span / 48.).round();
    let step = span / count;
    for i in 0..count.x as i32 {
        for j in 0..count.y as i32 {
            let p = a + (ivec2(i, j).as_vec2() + Vec2::splat(0.5)) * step;
            let seed = woods::pattern(p.as_ivec2());
            let colour = mix(0x85827a, 0xa39e91, woods::byte(seed, 1));
            art.rect(p, step - Vec2::splat(0.9), 0.097, colour);
            if woods::byte(seed, 2) > 0.93 {
                art.rect(p + step * 0.18, step * 0.4, 0.107, tint(colour, 0.81));
            }
        }
    }
}

// Stop bars, red equipment lines and a hatched area clear of the wingtips.
fn stands(art: &mut Inlay<'_>) {
    for side in [-1., 1.] {
        for (x, door, front, half) in [
            (430., 1405., 1578., 80.),
            (700., 1416., 1578., 97.),
            (970., 1406., 1578., 82.),
            (1240., 1420., 1578., 103.),
            (985., 2200., 2135., 68.),
            (1225., 2200., 2135., 68.),
        ] {
            let dir = if door < front { 1. } else { -1. };
            let at = |offset: f32, z| vec2((x + offset) * side, z);
            let stop = door + dir * 46.;
            art.strip(at(0., door), at(0., front), 3., 0.125, YELLOW);
            art.strip(at(-14., stop), at(14., stop), 3., 0.139, YELLOW);
            for s in [-1., 1.] {
                let p = at(s * half, front - dir * 35.);
                art.strip(at(s * half, door), p, 3., 0.125, 0x934737);
                art.strip(
                    p,
                    at(s * (half - 24.), front - dir * 11.),
                    3.,
                    0.125,
                    0x934737,
                );
            }
            if dir > 0. {
                for i in 0..5 {
                    let z = door + i as f32 * 15.;
                    art.strip(
                        at(-half + 6., z),
                        at(-half + 22., z + 16.),
                        2.7,
                        0.125,
                        WHITE,
                    );
                }
            } else {
                art.strip(
                    at(0., front),
                    vec2(side * DISPERSAL, front),
                    3.,
                    0.125,
                    YELLOW,
                );
            }
        }
    }
    // Two helipads beside the terminal, with the H parallel to the runway.
    for x in [-133., 133.] {
        let centre = vec2(x, 1526.);
        let edge =
            |n: usize| centre + Vec2::from_angle(n as f32 * std::f32::consts::TAU / 24.) * 44.;
        for i in 0..24 {
            let (a, b) = (edge(i), edge(i + 1));
            art.quad([centre, centre, a, b], 0.112, 0x5c6662);
            art.strip(a, b, 4., 0.127, WHITE);
        }
        for offset in [-13., 13.] {
            art.rect(centre + Vec2::X * offset, vec2(6., 48.), 0.127, WHITE);
        }
        art.rect(centre, vec2(20., 6.), 0.127, WHITE);
    }
}

fn guides(art: &mut Inlay<'_>) {
    // A continuous amber line on the taxi strip. Break the centre line
    // of each branch into paired holding bars before the active runway.
    for [a, b] in taxiways() {
        let [a, b] = [a, b].map(Vec2::from);
        art.strip(a, b, 3., 0.139, YELLOW);
        if a.y != RUNWAY {
            continue;
        }
        let d = (b - a).normalize();
        let s = d.perp();
        let hold = a + d * (95. / d.y.abs());
        for shift in [0., 6.] {
            let p = hold + d * shift;
            let edge = s * (TAXI_WIDTH * 0.48);
            art.strip(p - edge, p + edge, 2.4, 0.151, YELLOW);
            for k in -2..=2 {
                let mark = p + s * k as f32 * 8. - d * 12.;
                art.strip(mark - s * 2.4, mark + s * 2.4, 2.4, 0.151, YELLOW);
            }
        }
    }
    for sign in [-1., 1.] {
        let edge = sign * THRESHOLD;
        // Flared turnbacks lead onto the end of the parallel taxi strip.
        for x in [edge, sign * 350., sign * SERVICE] {
            let vertical = if x.abs() == SERVICE { -1. } else { 1. };
            let at = |dx: f32, dz: f32| vec2(x - sign * dx, TAXIWAY + vertical * dz);
            art.quad(
                [at(21., 21.), at(21., 53.), at(53., 21.), at(21., 21.)],
                0.084,
                0x55575a,
            );
            let point = |k: usize| {
                let theta = k as f32 * std::f32::consts::FRAC_PI_2 / 8.;
                at(54. * (1. - theta.sin()), 54. * (1. - theta.cos()))
            };
            for k in 0..8 {
                art.strip(point(k), point(k + 1), 3., 0.145, YELLOW);
            }
        }
        let stop = vec2(sign * (PERIMETER - 65.), TAXIWAY);
        art.rect(stop, vec2(26., 36.), 0.15, 0x9b4838);
        art.rect(stop, vec2(5., 26.), 0.162, WHITE);
    }
}

fn runway(art: &mut Inlay<'_>) {
    let centre = vec2(0., RUNWAY);
    art.rect(centre, vec2(LENGTH + 224., WIDTH + 26.), 0.158, 0x777267);
    art.rect(centre, vec2(LENGTH + 214., WIDTH), 0.165, 0x454749);
    // Different resurfacing contracts leave three slightly different
    // widths of asphalt with cold joints and wheel tracks either side.
    for side in [-1., 1.] {
        let stripe = |z| vec2(0., RUNWAY + side * z);
        art.rect(stripe(24.), vec2(LENGTH, 29.), 0.172, 0x505255);
        art.rect(stripe(40.), vec2(LENGTH, 2.8), 0.192, WHITE);
        for end in [-1., 1.] {
            let at = |x, z| vec2(end * (THRESHOLD - x), RUNWAY + side * z);
            for k in 0..8 {
                let seed = woods::pattern(ivec2(k, (side + end * 2.) as i32));
                let start = 292. + 215. * woods::byte(seed, 0);
                let extent = 250. + 370. * woods::byte(seed, 1);
                let depth = 4. + k as f32 * 1.6;
                art.strip(
                    at(start, depth),
                    at(start + extent, depth + 1.8),
                    1.3,
                    0.181,
                    0x38393b,
                );
            }
            // Aiming blocks flanked by receding touchdown-zone bars.
            art.rect(at(430., 24.), vec2(92., 13.), 0.192, WHITE);
            for (x, count) in [(270., 3), (620., 2), (810., 1)] {
                for n in 0..count {
                    art.rect(at(x, 30. - 5. * n as f32), vec2(42., 3.), 0.192, WHITE);
                }
            }
            for k in 0..6 {
                art.rect(at(62., 6. + 5.7 * k as f32), vec2(79., 4.5), 0.192, WHITE);
            }
            for x in [-95., -57.] {
                art.strip(at(x, 36.), at(x + 26., 0.), 4.5, 0.192, YELLOW);
            }
        }
        let line = vec2(side * (THRESHOLD - 21.), RUNWAY);
        art.rect(line, vec2(7., WIDTH - 8.), 0.192, WHITE);
    }
    for i in -20..=20 {
        art.rect(
            centre + Vec2::X * i as f32 * 89.,
            vec2(49., 3.4),
            0.192,
            WHITE,
        );
    }
    designators(art);
}

// Stroke the reciprocal runway numbers in the pilot's frame. Facing
// east, +Z is the pilot's right. Both axes reverse for the 27 approach.
fn designators(art: &mut Inlay<'_>) {
    let zero = &[(-8, -21), (-8, 21), (8, 21), (8, -21), (-8, -21)][..];
    let nine = &[(8, 0), (-8, 0), (-8, 21), (8, 21), (8, -21), (-8, -21)][..];
    let two = &[(-8, 21), (8, 21), (8, 0), (-8, 0), (-8, -21), (8, -21)][..];
    let seven = &[(-8, 21), (8, 21), (-5, -21)][..];
    for (heading, pair) in [(1., [zero, nine]), (-1., [two, seven])] {
        for (digit, offset) in pair.into_iter().zip([-14., 14.]) {
            let point = |(right, ahead): (i32, i32)| {
                vec2(
                    (164. - THRESHOLD + ahead as f32) * heading,
                    RUNWAY + (offset + right as f32) * heading,
                )
            };
            for &[a, b] in digit.array_windows() {
                let (a, b) = (point(a), point(b));
                let tip = (b - a).normalize() * 2.6;
                art.strip(a - tip, b + tip, 5.2, 0.20, WHITE);
            }
        }
    }
}
// The most-used stands have scalloped wheel tracks from turns and a set
// of short rubber streaks at each stop. Doors and taxi routes remain clear.
fn stand_wear(art: &mut Inlay<'_>) {
    for (x, z, turn) in [
        (-1240., 1448., 1.),
        (-975., 1466., -1.),
        (-700., 1485., 1.),
        (-430., 1438., -1.),
        (430., 1479., 1.),
        (700., 1464., -1.),
        (970., 1440., 1.),
        (1240., 1494., -1.),
    ] {
        for side in [-1., 1.] {
            let at = |i: i32| {
                let angle = std::f32::consts::FRAC_PI_2 * i as f32 / 12.;
                let r = 28. + side * 2.1;
                vec2(
                    x + turn * (28. - r * angle.cos()),
                    z + 18. + r * angle.sin(),
                )
            };
            let mut a = at(0);
            for i in 1..=12 {
                let b = at(i);
                art.strip(a, b, 1.4, 0.119, 0x69665f);
                a = b;
            }
            art.strip(
                at(0),
                vec2(x - side * turn * 2.1, z - 12.),
                1.3,
                0.119,
                0x67635d,
            );
            for k in 0..3 {
                let p = vec2(x + side * (10. + k as f32 * 1.9), z + 19.);
                art.strip(p, p + vec2(0.3, -22. + k as f32 * 3.), 0.87, 0.12, 0x716b62);
            }
        }
    }
    for (x, z) in crate::terrain::industry::PUMPS {
        art.rect(vec2(x, z), vec2(21., 35.), 0.114, 0x605e58);
        for side in [-1., 1.] {
            art.rect(vec2(x + side * 9.6, z), vec2(1.3, 35.), 0.143, YELLOW);
            for i in -2..=2 {
                let p = vec2(x + side * 6., z + i as f32 * 5.9);
                art.strip(p, p + vec2(side * 3.2, -3.2), 1.03, 0.143, YELLOW);
            }
        }
    }
}

#[test]
fn distant_chart_marks_both_thresholds_and_the_apron() {
    let board = Board::new(maps::airfield::BOARD);
    let mut geo = Geometry::default();
    board.chart(&mut geo, roads::chart_key(20.).unwrap());
    for p in [
        vec2(-THRESHOLD + 54., RUNWAY),
        vec2(THRESHOLD - 54., RUNWAY),
        vec2(0., APRONS[0][1][1]),
    ] {
        assert!(
            geo.land
                .points
                .iter()
                .any(|&v| { (Vec3::from(v).xz() * METRES - p).length() < 90. }),
            "missing flight line at {p}"
        );
    }
}

// Beyond neighbourhood scale the individual piano keys and taxi lights
// are subpixel. Retain the surveyed outline and group the paint strokes.
impl Board {
    pub(in crate::terrain) fn flight_chart(&self, land: &mut Batch, pixel: f32) {
        if pixel < 6. {
            return;
        }
        let mut art = Inlay { board: self, land };
        let paint = pixel.min(20.);
        let far = blend((pixel - 6.) / 11.);
        stand_chart(&mut art, far);
        if pixel >= 9. {
            dock_chart(&mut art);
        }
        for [a, b] in taxiways() {
            let [a, b] = [a, b].map(Vec2::from);
            if a.y == RUNWAY || a.y == TAXIWAY {
                art.strip(a, b, TAXI_WIDTH + paint * 1.75, 0.67, 0x252d37);
                art.strip(a, b, paint * 1.33, 0.77, 0xffc34d);
            }
        }
        let centre = vec2(0., RUNWAY);
        let half = WIDTH * 0.5 + paint * 1.94;
        art.rect(
            centre,
            vec2(LENGTH + 214., half * 2. + paint),
            0.86,
            0x756c59,
        );
        art.rect(centre, vec2(LENGTH + 207., half * 2.), 0.9, 0x172331);
        // Keep one clear pixel between the grouped approach marks. Block
        // lengths remain proportional to the actual touch-down distance.
        for sign in [-1., 1.] {
            art.rect(
                centre + Vec2::Y * sign * (half - paint * 0.55),
                vec2(LENGTH, paint),
                1.,
                0xc9d8d4,
            );
            let at = |x, z| vec2(sign * (THRESHOLD - x), RUNWAY + z);
            art.rect(at(15., 0.), vec2(paint * 1.3, half * 1.88), 1.09, 0x88eedb);
            for z in [-0.57, 0., 0.57] {
                art.rect(
                    at(92., z * half),
                    vec2(111. + 28. * far, half * 0.36),
                    1.15,
                    0xfffbee,
                );
            }
            for side in [-1., 1.] {
                art.rect(
                    at(430., side * half * 0.45),
                    vec2(110. + 19. * far, paint * 1.4),
                    1.15,
                    WHITE,
                );
                art.strip(
                    at(-90., side * half * 0.81),
                    at(-34., 0.),
                    paint * 1.35,
                    1.15,
                    0xffbc35,
                );
            }
        }
        for i in -9..=9 {
            art.rect(
                centre + Vec2::X * i as f32 * 186.,
                vec2(102., paint * 1.12),
                1.07,
                WHITE,
            );
        }
    }
}

// The concrete apron is lighter than the perimeter roads. Compress each
// hangar's manoeuvring space into a dark recess and a short tow stripe.
fn stand_chart(art: &mut Inlay<'_>, far: f32) {
    for [a, b] in APRONS {
        let [a, b] = [a, b].map(Vec2::from);
        let mid = a.midpoint(b);
        let edge = if b.y < RUNWAY { b.y } else { a.y };
        let span = b - a;
        art.rect(mid, span, 0.31, 0x41464c);
        art.rect(
            mid,
            span - Vec2::splat(29. * far + 6.),
            0.34,
            mix(0x9b9488, 0xc6c5b3, far),
        );
        art.rect(
            vec2(mid.x, edge),
            vec2(span.x, 12. + 17. * far),
            0.48,
            YELLOW,
        );
    }
    for sign in [-1., 1.] {
        for (x, w) in [(430., 160.), (700., 194.), (970., 164.), (1240., 206.)] {
            let at = |z| vec2(sign * x, z);
            art.rect(at(1494.), vec2(w, 164.), 0.38, 0x555757);
            art.rect(
                at(1497.),
                vec2(w - 23., 142.),
                0.41,
                mix(0x93928a, 0x747776, far),
            );
            art.rect(at(1549.), vec2(13. + 12. * far, 94.), 0.45, 0xffd364);
        }
        // The southern dispersal stands have separate entrances.
        for x in [985., 1225.] {
            art.rect(vec2(x * sign, 2220.), vec2(142., 122.), 0.39, 0x686c65);
        }
    }
}

// Pick out the stone-faced bank above the long bend. Follow the real
// shore in short sections, leaving water and the highway deck untouched.
fn dock_chart(art: &mut Inlay<'_>) {
    let board = art.board;
    let edge = |z: f32| {
        let (mut water, mut land) = (2200., 3030.);
        for _ in 0..11 {
            let x = (land + water) * 0.5;
            if board.shore(vec2(x, z) / METRES) > 0. {
                land = x;
            } else {
                water = x;
            }
        }
        vec2(land + 23., z)
    };
    for i in 0..17 {
        let a = edge(5000. + i as f32 * 85.);
        let b = edge(5085. + i as f32 * 85.);
        let w = match i {
            0 | 1 | 14.. => 65.,
            2..=5 => 185.,
            6 | 7 => 102.,
            _ => 145.,
        };
        let strip = |left: f32, right: f32| {
            [
                a + Vec2::X * left,
                b + Vec2::X * left,
                b + Vec2::X * right,
                a + Vec2::X * right,
            ]
        };
        art.quad(strip(0., w), 0.62, 0x534c45);
        art.quad(strip(14., w - 17.), 0.66, 0x968475);
        art.quad(strip(0., 33.), 0.71, 0xd7be8c);
    }
    // Match the actual coal stockpiles, central repair slip and shorter
    // salt pans. Each has its own frontage south of the rail crossing.
    for (x, w, ink) in [
        (-4400_f32, 382., 0x756351),
        (0., 718., 0x918574),
        (4400., 330., 0xb1aa93),
    ] {
        let at = |dx, z| vec2(x + dx, z);
        art.rect(at(0., 8660.), vec2(w, 536.), 0.45, 0x38363b);
        art.rect(at(0., 8660.), vec2(w - 38., 496.), 0.51, ink);
        art.rect(at(0., 8902.), vec2(w, 39.), 0.68, 0xebcc92);
        if x == 0. {
            for side in [-1., 1.] {
                art.rect(at(side * 125., 8635.), vec2(31., 490.), 0.66, 0xe4caa1);
            }
            art.rect(at(0., 8670.), vec2(164., 470.), 0.63, 0x424a4d);
            art.rect(at(0., 8590.), vec2(310., 53.), 0.72, 0xe38545);
        } else {
            for z in [8488., 8696.] {
                art.rect(
                    at(x.signum() * 22., z),
                    vec2(w * 0.45, 139.),
                    0.67,
                    if x < 0. { 0x312e32 } else { 0xe9e3bf },
                );
            }
        }
    }
}

#[test]
fn theatre_marks_both_runway_ends_the_servicing_stands_and_the_east_canal() {
    let board = Board::new(maps::airfield::BOARD);
    let mut chart = Batch::default();
    board.flight_chart(&mut chart, 18.);
    let points = chart
        .points
        .iter()
        .map(|&v| Vec3::from(v).xz() * METRES)
        .collect::<Vec<_>>();
    for sign in [-1., 1.] {
        let stand = vec2(sign * 1240., 1460.);
        let keys = points
            .iter()
            .filter(|p| {
                (p.x - sign * (THRESHOLD - 88.)).abs() < 88.
                    && (p.y - RUNWAY).abs() > 40.
                    && (p.y - RUNWAY).abs() < 77.
            })
            .count();
        assert!(keys > 6, "missing high contrast threshold keys at {sign}");
        assert!(
            points.iter().any(|p| p.distance(stand) < 96.),
            "missing stand at {stand}"
        );
    }
    let canal = points
        .iter()
        .filter(|p| (4900.0..6280.).contains(&p.y) && (2300.0..2950.).contains(&p.x))
        .count();
    assert!(canal > 36, "missing offset east quay");
    assert!(
        !points
            .iter()
            .any(|p| p.y > 3000. && board.shore(*p / METRES) * METRES < -7.),
        "spurious canal crossing"
    );
}
