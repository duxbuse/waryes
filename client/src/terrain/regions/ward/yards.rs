//! Municipal workshops, lumber handling and orchard collection on the
//! west side of Cinder. The pads and the equipment share the same survey.
use super::*;

#[derive(Clone, Copy)]
enum Use {
    Workshop,
    Freight,
    Fuel,
    Timber,
    Fruit,
}

struct Yard {
    at: Vec2,
    half: Vec2,
    kind: Use,
}

const fn yard(x: f32, z: f32, w: f32, d: f32, kind: Use) -> Yard {
    Yard {
        at: Vec2::new(x, z),
        half: Vec2::new(w * 0.5, d * 0.5),
        kind,
    }
}

const YARDS: [Yard; 6] = [
    yard(-5711., -69., 63., 42., Use::Workshop),
    yard(-5711., 69., 57., 41., Use::Freight),
    yard(-5612., 4621., 47., 79., Use::Fuel),
    yard(-7153., 461., 71., 44., Use::Timber),
    yard(-7468., 676., 35., 27., Use::Timber),
    yard(-687., 5259., 30., 21., Use::Fruit),
];

pub(super) fn prepared(p: Vec2) -> bool {
    YARDS
        .iter()
        .any(|yard| ((p - yard.at).abs() - yard.half).max_element() < 3.)
}

// Shared cross sections follow the curve at each turn. Cinder and broken
// gravel grade out before the grade of the road itself begins.
fn drive(art: &mut Inlay<'_>, points: &[(f32, f32)], width: f32, colour: u32) {
    // Round each corner but keep both road junctions pinned. Short spans
    // let wheel wear fade across patches of compacted gravel.
    let control: Vec<_> = points.iter().map(|&(x, y)| vec2(x, y)).collect();
    let mut samples = vec![control[0]];
    for &[a, b] in control.array_windows() {
        let steps = (a.distance(b) / 8.).ceil().max(2.) as usize;
        for i in 0..steps {
            samples.push(a.lerp(b, (i as f32 + 0.5) / steps as f32));
        }
    }
    samples.push(*control.last().unwrap());
    let seed = |i: usize| woods::pattern(samples[i].as_ivec2());
    let section = |i: usize| {
        let p = samples[i];
        let d = (samples[(i + 1).min(samples.len() - 1)] - samples[i.saturating_sub(1)])
            .normalize()
            .perp();
        let half = width * 0.5;
        let shift = (woods::byte(seed(i), 0) - 0.5) * 0.65;
        let track = 1.23 + width * 0.03;
        let left = shift - track;
        let right = shift + track;
        let w = 0.28 + woods::byte(seed(i), 2) * 0.36;
        let v = 0.32 + woods::byte(seed(i), 3) * 0.28;
        [
            -half - 3.,
            -half,
            left - w,
            left + w,
            right - v,
            right + v,
            half,
            half + 3.,
        ]
        .map(|offset| p + d * offset)
    };
    // Weight the wear at the cross sections, so both sides of a bend
    // agree and the traffic marks fade out at each end of the lane.
    let rut = |i: usize, side: u32| {
        if i == 0 || i + 1 == samples.len() {
            colour
        } else {
            let wear = woods::byte(seed(i), 1) * 0.68 + woods::byte(seed(i), side) * 0.32;
            tint(colour, 1. - 0.30 * blend((wear - 0.18) * 1.4))
        }
    };
    for i in 0..samples.len() - 1 {
        let (a, b) = (section(i), section(i + 1));
        for j in 0..7 {
            let strip = [a[j], b[j], b[j + 1], a[j + 1]];
            match j {
                0 => basin::grade(art, strip, [None, Some(colour)], 0.191),
                6 => basin::grade(art, strip, [Some(colour), None], 0.191),
                2 | 4 => {
                    let start = art.land.points.len();
                    let [p, q, r, s] = strip;
                    let from = (s - p).normalize().perp();
                    let to = (r - q).normalize().perp();
                    let side = if j == 2 { 2 } else { 3 };
                    let (low, high) = (rut(i, side), rut(i + 1, side));
                    art.board
                        .drape_surface(strip.map(|v| v / METRES), 0.191, |tri| {
                            let ink = tri.map(|v| {
                                let pos = v.xz() * METRES;
                                let u = (pos - p).dot(from).abs();
                                let w = (pos - q).dot(to).abs();
                                mix(low, high, u / (u + w).max(0.01))
                            });
                            art.land.colored_tri(tri[0], tri[1], tri[2], ink);
                        });
                    art.land.paving(start, art.board.id);
                }
                _ => art.quad(strip, 0.191, colour),
            }
        }
    }
}

pub(super) fn draw(art: &mut Inlay<'_>) {
    for yard in YARDS {
        let Yard { at, half, kind } = yard;
        let base = match kind {
            Use::Workshop => 0x645d58,
            Use::Freight => 0x817768,
            Use::Fuel => 0x676563,
            Use::Timber => 0x7b6249,
            Use::Fruit => 0x967b51,
        };
        let hard = matches!(kind, Use::Fuel | Use::Workshop | Use::Freight);
        let (w, d) = (half.x, half.y);
        let rim = [
            (-w, -d + 5.),
            (-w + 6., -d),
            (w - 4., -d),
            (w, -d + 4.),
            (w, d - 6.),
            (w - 5., d),
            (-w + 7., d),
            (-w, d - 5.),
            (-w, -d + 5.),
        ]
        .map(|(x, y)| at + vec2(x, y));
        for &[a, b] in rim.array_windows() {
            art.quad([a, b, at, at], 0.129, base);
            let outer = |p: Vec2| at + (p - at) * (1. + 4. / d);
            basin::grade(art, [a, b, outer(b), outer(a)], [Some(base), None], 0.129);
        }
        if hard {
            for i in -2..=2 {
                let p = at + Vec2::X * w * i as f32 * 0.32;
                art.rect(
                    p,
                    vec2(0.32 * w - 0.42, d * 1.83),
                    0.137,
                    tint(base, 1.08 + (i + 2) as f32 * 0.026),
                );
            }
            for end in [-1., 1.] {
                if (matches!(kind, Use::Freight) && end < 0.)
                    || (matches!(kind, Use::Workshop) && end > 0.)
                {
                    continue;
                }
                let p = at + Vec2::Y * (d - 3.) * end;
                art.strip(
                    p - Vec2::X * (w - 6.),
                    p + Vec2::X * (w - 6.),
                    0.83,
                    0.151,
                    0xc8ac76,
                );
                let stalls = if matches!(kind, Use::Fuel) { 3 } else { 5 };
                for k in 0..=stalls {
                    let q = p + vec2((w - 6.) * (2. * k as f32 / stalls as f32 - 1.), 0.);
                    let aged = woods::byte(woods::pattern(q.as_ivec2()), 2);
                    let tip = q - Vec2::Y * (5. + 3. * aged) * end;
                    art.strip(q, tip, 0.5, 0.153, mix(0x938268, 0xcfb688, aged));
                }
            }
        } else {
            for i in 0..29 {
                let seed = woods::pattern(at.as_ivec2() + ivec2(i, 45));
                let p =
                    at + half * vec2(woods::byte(seed, 0) - 0.5, woods::byte(seed, 1) - 0.5) * 1.6;
                art.strip(
                    p,
                    p + vec2(2.9, 0.45),
                    0.65,
                    0.148,
                    tint(base, 0.72 + 0.64 * woods::byte(seed, 2)),
                );
            }
        }
    }
    // The front walks have two breaks. A through lane serves the
    // inspection pit and the freight siding between the terraced houses.
    for side in [-1_f32, 1.] {
        let loop_road = [
            (-5752., 5.),
            (-5752., 42.),
            (-5749., 54.),
            (-5743., 61.),
            (-5734., 63.),
            (-5690., 63.),
            (-5677., 60.),
            (-5672., 51.),
            (-5669., 37.),
            (-5669., 6.),
        ]
        .map(|(x, z)| (x, z * side));
        drive(art, &loop_road, 9., 0x645f58);
    }
    drive(
        art,
        &[
            (-5553., 4568.),
            (-5591., 4589.),
            (-5600., 4601.),
            (-5603., 4613.),
            (-5601., 4638.),
            (-5597., 4646.),
            (-5563., 4661.),
        ],
        10.,
        0x826c56,
    );
    // Timber track in two branches along the tree line. Stay clear of
    // the woods so the real treeline remains visible from the gun line.
    drive(
        art,
        &[
            (-7600., 600.),
            (-7512., 592.),
            (-7455., 565.),
            (-7368., 492.),
            (-7310., 459.),
            (-7251., 453.),
            (-7190., 467.),
            (-7139., 467.),
        ],
        8.,
        0x897052,
    );
    drive(
        art,
        &[
            (-7512., 592.),
            (-7487., 602.),
            (-7476., 618.),
            (-7466., 658.),
            (-7467., 679.),
            (-7478., 698.),
            (-7514., 721.),
            (-7563., 744.),
        ],
        7.,
        0x77664d,
    );
    // Market's headland already carries a dirt lane. Sweep a pair of
    // wheel marks onto it and let the gravel run out before the first tree.
    let path = [
        (-687., 5253., 1.),
        (-687., 5245., 0.78),
        (-687.4, 5240., 1.),
        (-689., 5236., 0.96),
        (-692., 5233., 1.),
        (-696., 5231., 0.88),
        (-701., 5229., 0.79),
        (-706., 5227., 0.62),
        (-710., 5225., 0.3),
        (-712., 5224., 0.),
    ];
    let centre = |i: usize| vec2(path[i].0, path[i].1);
    let section = |i: usize| {
        let p = centre(i);
        let side = (centre((i + 1).min(path.len() - 1)) - centre(i.saturating_sub(1)))
            .normalize()
            .perp();
        let wear = path[i].2;
        let t = 1.45 * wear;
        let r = 3.8 * wear + 0.15;
        [-r, -t * 1.44, -t, -t * 0.43, 0., t * 0.47, t, t * 1.38, r].map(|d| p + side * d)
    };
    let gravel = 0x917349;
    let rut = 0x755638;
    let middle = 0x89704e;
    let tones = [
        None,
        Some(gravel),
        Some(rut),
        Some(gravel),
        Some(middle),
        Some(gravel),
        Some(rut),
        Some(gravel),
        None,
    ];
    let start = art.land.points.len();
    for i in 0..path.len() - 1 {
        let (a, b) = (section(i), section(i + 1));
        for (j, &ink) in tones.array_windows().enumerate() {
            basin::grade(art, [a[j], b[j], b[j + 1], a[j + 1]], ink, 0.191);
        }
    }
    // At the pickup end both shoulders run onto the packed earth of the
    // apron. Feather the grooves and the darker verge into that surface.
    let earth = Color::srgb_u8(0x96, 0x7b, 0x51).to_linear();
    for (v, shade) in art.land.points[start..]
        .iter()
        .zip(&mut art.land.colors[start..])
    {
        let f = blend(((v[2] * METRES - 5244.) / 7.).clamp(0., 1.));
        for (channel, target) in shade.iter_mut().zip([earth.red, earth.green, earth.blue]) {
            *channel += f * (target - *channel);
        }
    }
}

impl Board {
    pub(in crate::terrain) fn outlying_equipment(&self, geo: &mut Geometry) {
        for Yard { at, half, kind } in YARDS {
            let ground = |x, z| {
                let p = (at + vec2(x, z)) / METRES;
                point(p, self.surface(p))
            };
            let land = &mut geo.land;
            let block = |mesh: &mut Batch, p: Vec3, y: f32, size: Vec3, colour| {
                mesh.block(p + Vec3::Y * (y / METRES), size / METRES, colour);
            };
            match kind {
                Use::Fuel | Use::Workshop => {
                    let fuel = matches!(kind, Use::Fuel);
                    let (x, z) = if fuel { (-10., 11.) } else { (13., -9.) };
                    let p = ground(x, z);
                    let paint = if fuel { 0xac4c33 } else { 0x446d6b };
                    // Open-sided inspection canopy with a white fascia
                    // and lamps over the two maintenance stands.
                    for side in [-1_f32, 1.] {
                        for end in [-1., 1.] {
                            let foot = ground(x + side * 9., z + end * 5.);
                            let top = (p.y - foot.y) * METRES + 7.;
                            block(
                                land,
                                foot,
                                (top - 0.5) * 0.5,
                                vec3(0.65, top + 0.5, 0.65),
                                0x3c3c3c,
                            );
                            block(land, foot, 1.4, vec3(1.2, 2.7, 1.2), 0xe7a637);
                        }
                        let bay = ground(x + side * 5., z);
                        block(land, bay, 0.31, vec3(2.4, 1.1, 9.), 0x878579);
                        block(land, bay, 2.2, vec3(2.2, 3.8, 3.), paint);
                        block(
                            &mut geo.fire,
                            p + Vec3::X * (side * 5. / METRES),
                            6.56,
                            vec3(2.1, 0.42, 2.8),
                            0x997658,
                        );
                    }
                    block(land, p, 7.1, vec3(23.4, 0.8, 13.5), 0xdbccac);
                    block(land, p, 7.9, vec3(23.6, 0.95, 13.8), paint);
                    for n in -3..=3 {
                        block(
                            land,
                            p + Vec3::X * (n as f32 * 3. / METRES),
                            8.47,
                            vec3(0.31, 0.26, 13.5),
                            tint(paint, 1.24),
                        );
                    }
                    // A manifold of fuel tanks and a separate oil store at
                    // the workshop. The foot of each tank is sunk into its pad.
                    let tanks = if fuel {
                        [
                            (-13., -24., 2.7, 5.2),
                            (-6., -24., 2.7, 5.2),
                            (-13., -17., 2.7, 5.2),
                            (-6., -16., 1.8, 3.1),
                            (-14., -10., 1.9, 3.4),
                        ]
                    } else {
                        [
                            (-23., -11., 2., 3.),
                            (-18., -11., 2., 3.),
                            (-12., -10., 1.7, 2.8),
                            (-8., -10., 1.7, 2.8),
                            (-4., -10., 1.7, 2.8),
                        ]
                    };
                    for (x, z, r, h) in tanks {
                        let drum = ground(x, z);
                        let body = if h > 4. { 0x526465 } else { 0x8d5241 };
                        for (y, rad, depth, ink) in [
                            (-0.6, r, h + 0.6, body),
                            (h * 0.68, r + 0.06, 0.24, 0xd5ba78),
                            (h, r + 0.08, 0.24, 0xc5bda9),
                            (h + 0.22, r * 0.25, 0.33, 0x483a32),
                        ] {
                            land.taper(
                                drum + Vec3::Y * (y / METRES),
                                rad / METRES,
                                rad / METRES,
                                depth / METRES,
                                12,
                                ink,
                            );
                        }
                    }
                    if fuel {
                        // Secured crates of filters and spare parts, away
                        // from the pump exits and the lorry turning circle.
                        for (x, z, w, h) in [
                            (-14., -3., 5.4, 1.8),
                            (-8., -3., 4.2, 2.6),
                            (-13., 30., 6.8, 2.4),
                        ] {
                            let base = ground(x, z);
                            block(land, base, h * 0.5 - 0.2, vec3(w, h + 0.4, 3.8), 0xa17a50);
                            for side in [-1., 1.] {
                                block(
                                    land,
                                    base + Vec3::X * (side * w * 0.32 / METRES),
                                    h,
                                    vec3(0.36, 0.22, 3.86),
                                    0x413e38,
                                );
                            }
                        }
                    }
                }
                Use::Timber => {
                    // Separate piles of sleepers with contrasting end
                    // grain and steel bands, opening towards the track.
                    let big = half.x > 20.;
                    for stack in 0..if big { 3 } else { 1 } {
                        let x = if big { -21. + stack as f32 * 21. } else { -7. };
                        let z = if big { -9. } else { 0. };
                        let root = ground(x, z);
                        for i in 0..5 {
                            let p = root + Vec3::Z * ((i as f32 - 2.) * 1.7 / METRES);
                            let length = if big { 16. } else { 10. } + (i % 3) as f32;
                            let h = 2.8 + 0.96 * (stack % 2) as f32;
                            block(
                                land,
                                p,
                                h * 0.43,
                                vec3(length, h, 1.57),
                                [0x795132, 0x92603a, 0x855139][i % 3],
                            );
                            for side in [-1_f32, 1.] {
                                block(
                                    land,
                                    p + Vec3::X * (side * length * 0.5 / METRES),
                                    h * 0.47,
                                    vec3(0.18, h, 1.53),
                                    0xc29a6c,
                                );
                                block(
                                    land,
                                    p + Vec3::X * (side * length * 0.3 / METRES),
                                    h * 0.95,
                                    vec3(0.45, 0.22, 1.73),
                                    0x32373b,
                                );
                            }
                        }
                    }
                }
                Use::Fruit | Use::Freight => {
                    let fruit = matches!(kind, Use::Fruit);
                    // Produce goes straight into an open slatted crate.
                    // Pallets at the siding have corrugated steel lids.
                    let loads = if fruit {
                        // Leave an aisle for the picker. A pair of partly
                        // filled baskets faces the covered shipping load.
                        [
                            (-10., -2., 4.6, 1.4, 3.7),
                            (-10., 3., 4.4, 1.8, 3.3),
                            (-4., 4., 5., 2.4, 4.1),
                            (6., 4., 8., 2.8, 4.6),
                            (9., -3., 3.8, 1.3, 4.4),
                        ]
                    } else {
                        [
                            (-19., 9., 7., 3.6, 11.),
                            (-11., 8., 6., 2.8, 9.),
                            (1., 7., 9., 4.3, 6.),
                            (1., 14., 9., 2.6, 5.),
                            (16., 10., 8., 3.2, 11.),
                        ]
                    };
                    for (i, (x, z, w, h, d)) in loads.into_iter().enumerate() {
                        let p = ground(x, z);
                        block(
                            land,
                            p,
                            h * 0.5 - 0.2,
                            vec3(w, h + 0.4, d),
                            if fruit {
                                0x956334
                            } else {
                                [0x516162, 0xb8673c, 0x918373][i % 3]
                            },
                        );
                        if fruit && i == 3 {
                            block(land, p, h, vec3(w + 0.2, 0.42, d + 0.2), 0x476062);
                            for side in [-1., 1.] {
                                block(
                                    land,
                                    p + Vec3::X * (side * 2.3 / METRES),
                                    h + 0.25,
                                    vec3(0.4, 0.14, d + 0.2),
                                    0xb6a788,
                                );
                            }
                            continue;
                        }
                        for end in [-1., 1.] {
                            block(
                                land,
                                p + Vec3::Z * (end * d * 0.43 / METRES),
                                h,
                                vec3(w, 0.34, 0.54),
                                0xb89c70,
                            );
                        }
                        for j in -2..=2 {
                            let a = p + Vec3::X * (w * j as f32 * 0.16 / METRES);
                            block(
                                land,
                                a,
                                h,
                                vec3(w * 0.12, 0.4, d * 0.69),
                                if fruit {
                                    [0x99513a, 0xb7b348, 0xd69536, 0x91583b, 0x70472f][i]
                                } else {
                                    0x737779
                                },
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn market_lane_meets_the_pickup_pad_without_a_dark_notch() {
    let board = Board::new(1);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let mut end = 0;
    for (&p, shade) in land.points.iter().zip(&land.colors) {
        let p = Vec3::from(p);
        let q = p.xz() * METRES;
        if (q.y - 5253.).abs() < 0.01
            && ((p.y - board.surface(p.xz())) * board.scale - 0.191).abs() < 0.01
            && (q.x + 687.).abs() < 6.
        {
            end += 1;
            assert!(shade[0] > 0.24, "dark seam at {q}: {shade:?}");
        }
    }
    assert!(end > 0);
}

#[test]
fn market_pickup_track_feathers_into_the_orchard() {
    let board = Board::new(1);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let mut widths = Vec::new();
    for &v in &land.points {
        let p = Vec3::from(v).xz() * METRES;
        if p.x < -700. && p.x > -740. && (p.y - 5228.).abs() < 8. {
            assert!(p.x > -714., "dirt spur crosses the orchard at {p}");
            widths.push(p.x.round() as i32);
        }
    }
    widths.sort();
    widths.dedup();
    assert!(
        widths.len() >= 3,
        "blunt end to the dirt spur at {widths:?}"
    );
}

#[test]
fn tyre_tracks_fade_to_the_service_lanes_colour_at_the_junction() {
    let board = Board::new(1);
    let mut land = Batch::default();
    drive(
        &mut Inlay {
            board: &board,
            land: &mut land,
        },
        &[(-5752., 5.), (-5752., 42.), (-5749., 54.)],
        9.,
        0x645f58,
    );
    let mut shades = vec![];
    for (&v, &colour) in land.points.iter().zip(&land.colors) {
        let p = Vec3::from(v).xz() * METRES;
        if (p.y - 5.).abs() < 0.02 && (p.x + 5752.).abs() <= 2. {
            shades.push(colour);
        }
    }
    assert!(!shades.is_empty());
    assert!(shades.iter().all(|&c| c == shades[0]), "{shades:?}");
}

#[test]
fn pump_canopy_ribs_rest_on_the_roof_even_on_sloping_ground() {
    let board = Board::new(1);
    let mut geo = Geometry::default();
    board.outlying_equipment(&mut geo);
    let centre = vec2(-5622., 4632.);
    let base = board.surface(centre / METRES) * METRES;
    let top = geo
        .land
        .points
        .iter()
        .map(|&v| Vec3::from(v) * METRES)
        .filter(|p| (p.xz() - centre).abs().max_element() <= 11.)
        .map(|p| p.y - base)
        .fold(0_f32, f32::max);
    assert!((top - 8.6).abs() < 0.01, "highest roof rib at {top}");
}
