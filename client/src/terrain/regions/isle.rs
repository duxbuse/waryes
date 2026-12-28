//! Black Isle’s paths and buried foundations continue below the rebuilt abbey.
use super::*;
mod landings;
pub(super) use landings::draw as landings;
use woods::{byte, pattern};

const LIMESTONE: u32 = 0xb2a68a;
const MORTAR: u32 = 0x787566;
const SLATE: u32 = 0x51535a;

pub(super) fn draw(art: &mut Inlay<'_>) {
    abbey(art);
    crossings(art);
    coldwatch(art);
    headlands(art);
    yards(art);
    approaches(art);
}

// Twin kerbs and worn sections of stone on the path up from the old abbey.
fn walk(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32) {
    let n = (b - a).normalize().perp() * width;
    art.strip(a, b, width * 1.25, 0.082, 0x676353);
    art.strip(a, b, width, 0.095, 0x918669);
    for side in [-0.44, 0.44] {
        let d = n * side;
        art.strip(a + d, b + d, width * 0.09, 0.106, LIMESTONE);
    }
    let count = (a.distance(b) / 13.).ceil() as usize;
    for i in 0..count {
        let p = a.lerp(b, i as f32 / count as f32);
        let q = a.lerp(b, (i + 1) as f32 / count as f32);
        let seed = pattern(p.as_ivec2());
        if byte(seed, 0) < 0.26 {
            continue;
        }
        let d = n * (byte(seed, 1) - 0.5) * 0.2;
        art.strip(
            p + d,
            p.lerp(q, 0.9) + d,
            width * 0.5,
            0.118,
            mix(0x8f866f, LIMESTONE, byte(seed, 2)),
        );
    }
}

// Incomplete wall courses, with a few stones still in place above the mortar.
fn footing(art: &mut Inlay<'_>, a: Vec2, b: Vec2) {
    let n = (a.distance(b) / 9.).max(1.) as usize;
    art.strip(a, b, 8., 0.111, 0x625d51);
    for i in 0..n {
        let p = a.lerp(b, i as f32 / n as f32);
        let q = a.lerp(b, (i as f32 + 0.94) / n as f32);
        let key = pattern(p.as_ivec2());
        if byte(key, 0) > 0.14 {
            art.strip(p, q, 5.5, 0.123, mix(0x8d8368, 0xcab99b, byte(key, 1)));
        }
    }
}

fn abbey(art: &mut Inlay<'_>) {
    // Follow the top of the allotments, then turn at the orchard wall.
    // The two short landings sit either side of the rail bed at z = -340.
    let path = [
        vec2(-636., -805.),
        vec2(-632., -771.),
        vec2(-540., -749.),
        vec2(-438., -730.),
        vec2(-381., -578.),
        vec2(-320., -389.),
        vec2(-320., -357.),
    ];
    for &[a, b] in path.array_windows() {
        walk(art, a, b, 13.);
    }
    for z in [-365., -315.] {
        art.rect(vec2(-320., z), vec2(30., 17.), 0.119, MORTAR);
        for i in -1..=1 {
            art.rect(
                vec2(-320., z + i as f32 * 5.),
                vec2(27., 4.),
                0.133,
                LIMESTONE,
            );
        }
    }
    walk(art, vec2(-320., -323.), vec2(-320., -220.), 15.);
    // Nave, surviving column bases and a splayed eastern apse. Leave a
    // breach on the south side where the stone was taken for the road.
    let choir = vec2(-99., -220.);
    art.rect(vec2(-210., -220.), vec2(222., 75.), 0.063, 0x81765d);
    walk(art, vec2(-326., -220.), choir, 21.);
    let rim = |i| choir + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8) * 38.;
    for i in -4..4 {
        let (a, b) = (rim(i), rim(i + 1));
        art.quad([choir, a, a.midpoint(b), b], 0.072, 0x94866d);
        footing(art, a, b);
    }
    for sign in [-1., 1.] {
        let edge = |x, y: f32| vec2(x, -220. + sign * y);
        footing(art, edge(-322., 38.), edge(-241., 38.));
        footing(art, edge(-191., 38.), edge(-99., 38.));
        footing(art, edge(-322., 38.), edge(-322., 12.));
        for i in 0..10 {
            if (i == 6 && sign > 0.) || (i == 1 && sign < 0.) {
                continue;
            }
            let foot = edge(-301. + i as f32 * 22., 19.);
            art.rect(foot, Vec2::splat(10.), 0.122, SLATE);
            art.rect(foot, Vec2::splat(7.), 0.133, LIMESTONE);
        }
    }
    footing(art, vec2(-241., -258.), vec2(-241., -298.));
    footing(art, vec2(-241., -298.), vec2(-191., -298.));
    footing(art, vec2(-191., -298.), vec2(-191., -258.));
    // Cross the former herb garden in the cloister south of the nave.
    let garth = vec2(-226., -117.);
    art.rect(garth, vec2(131., 114.), 0.061, 0x657148);
    walk(art, vec2(-226., -219.), vec2(-226., 0.), 11.);
    walk(art, vec2(-294., -117.), vec2(-159., -117.), 8.);
    for (x, z) in [(-294., -58.), (-158., -91.)] {
        walk(art, vec2(x, -179.), vec2(x, z), 13.);
    }
    walk(art, vec2(-294., -58.), vec2(-224., -58.), 12.);
    walk(art, vec2(-226., 0.), vec2(-173., 0.), 13.);
    // Chamfered forecourt, widened on the west where the steps descend.
    for (x, z, cut, lift, colour) in [
        (148., 70., 31., 0.064, 0x67614e),
        (140., 64., 28., 0.075, 0xafa089),
        (135., 59., 25., 0.087, MORTAR),
        (130., 54., 23., 0.102, 0x92876e),
    ] {
        art.rect(Vec2::ZERO, vec2(2. * (x - cut), 2. * z), lift, colour);
        for sign in [-1., 1.] {
            let edge = |u, h| vec2(sign * u, h);
            art.quad(
                [
                    edge(x - cut, -z),
                    edge(x, cut - z),
                    edge(x, z - cut),
                    edge(x - cut, z),
                ],
                lift,
                colour,
            );
        }
    }
    for row in -3i32..=3 {
        for col in -6i32..=6 {
            let p = vec2(17. * col as f32, 14. * row as f32);
            let seed = pattern(p.as_ivec2());
            if row.abs() + col.abs() > 8 || byte(seed, 0) < 0.19 {
                continue;
            }
            art.rect(
                p,
                vec2(16., 13.),
                0.113,
                mix(0x8c7c66, 0xb9aa90, byte(seed, 1)),
            );
        }
    }
    for i in 0..6 {
        art.rect(
            vec2(-148. - i as f32 * 5., 0.),
            vec2(4., 63. - i as f32 * 2.),
            0.128,
            LIMESTONE,
        );
    }
}

// Worn corners trace the inside of a turn. Each fan reaches both road
// edges tangentially. Use different radii so the wear follows the curve.
fn turn(art: &mut Inlay<'_>, p: Vec2, a: Vec2, b: Vec2, ink: u32) {
    // The survey vectors give directions down the roads. Extending
    // the fan to their full length crosses fences on the tighter bends.
    let [a, b] = [a, b].map(|arm| arm.clamp_length_max(74.));
    let corner = |t: f32| p + a * (1. - t).powi(2) + b * t.powi(2);
    for i in 0..12 {
        let left = corner(i as f32 / 12.);
        let right = corner((i + 1) as f32 / 12.);
        let strip = |lo, hi| {
            [
                p.lerp(left, lo),
                p.lerp(left, hi),
                p.lerp(right, hi),
                p.lerp(right, lo),
            ]
        };
        let start = art.land.points.len();
        art.quad(strip(0., 0.8), 0.071, ink);
        let rim = art.land.points.len();
        art.quad(strip(0.8, 1.), 0.071, ink);
        // Fade perpendicular to each chord, including vertices where
        // a terrain triangle clips the strip.
        let normal = (right - left).normalize().perp();
        let reach = (left - p).dot(normal);
        for (v, c) in art.land.points[rim..]
            .iter()
            .zip(&mut art.land.colors[rim..])
        {
            let ratio = (Vec3::from(*v).xz() * METRES - p).dot(normal) / reach;
            c[3] = ((1. - ratio) * 5.).clamp(0., 1.);
        }
        art.land.gravel(start, art.board.id);
        for r in [0.68, 0.80] {
            art.quad(strip(r, r + 0.045), 0.085, tint(ink, 0.83));
        }
    }
}

fn crossings(art: &mut Inlay<'_>) {
    let weir = vec2(0., -5200.);
    let jetty = vec2(0., 5200.);
    // At North Weir the drain skirts both roads and returns to a grated
    // sump on the uphill side. The worn stone is level with the turf.
    let p = weir + vec2(87., -61.);
    let dims = vec2(153., 101.);
    art.rect(p, dims, 0.07, 0x5e594c);
    art.rect(p, dims - 6., 0.085, 0x918774);
    for i in 0..6 {
        let at = p + vec2(i as f32 * 21. - 54., 0.);
        art.rect(
            at,
            vec2(19., 78.),
            0.096,
            tint(0x998f78, 0.94 + (i * 5 % 7) as f32 * 0.02),
        );
        art.rect(at + vec2(0., -35.), vec2(18., 5.), 0.111, MORTAR);
    }
    for (a, b) in [
        (vec2(-66., -52.), vec2(-66., 40.)),
        (vec2(-66., 40.), vec2(76., 40.)),
    ] {
        art.strip(p + a, p + b, 6., 0.113, 0x555546);
    }
    for i in 0..7 {
        art.rect(
            p + vec2(-66. + i as f32 * 3., 40.),
            vec2(1.6, 9.),
            0.125,
            0x9e9380,
        );
    }
    // Jetty's former fish auction has a timber loading edge on its north
    // side. Bays wear out independently around the two entrance ramps.
    let yard = jetty + vec2(-124., -51.);
    art.rect(yard, vec2(208., 78.), 0.072, 0x615444);
    art.rect(yard, vec2(202., 72.), 0.082, 0x827863);
    for x in [-93., 64.] {
        art.quad(
            [
                vec2(x, -15.),
                vec2(x + 29., -15.),
                vec2(x + 47., 51.),
                vec2(x - 17., 51.),
            ]
            .map(|d| yard + d),
            0.09,
            0x94856d,
        );
    }
    for i in 0..7 {
        let bay = yard + vec2(-81. + 27. * i as f32, -19.);
        art.rect(bay, vec2(26., 29.), 0.105, 0x52443b);
        for j in 0..5 {
            let key = pattern(ivec2(i, j));
            art.rect(
                bay + vec2(0., 5.4 * (j as f32 - 2.)),
                vec2(24., 4.9),
                0.12,
                mix(0x796449, 0x99896f, byte(key, 0)),
            );
        }
    }
    turn(art, weir, -Vec2::X * 144., Vec2::Y * 124., 0x877a61);
    turn(art, jetty, Vec2::X * 79., -Vec2::Y * 131., 0x736652);
}

fn headlands(art: &mut Inlay<'_>) {
    // Lockfast's former signal mast stood on this circular bed. Marks
    // around its foot show the bearings of the two channels.
    let signal = vec2(294., -7030.);
    walk(art, signal, vec2(214., -7030.), 13.);
    for i in 0..24 {
        let at = |k, radius: f32| {
            signal + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.) * radius
        };
        let course = |l, h| [at(i, l), at(i, h), at(i + 1, h), at(i + 1, l)];
        art.quad(course(0., 14.), 0.121, SLATE);
        art.quad(course(14., 44.), 0.121, 0x8c826d);
        art.quad(
            course(44., 51.),
            0.121,
            if i % 6 == 0 { SLATE } else { MORTAR },
        );
        if i % 3 == 0 {
            art.strip(at(i, 26.), at(i, 48.), 3., 0.134, LIMESTONE);
        }
    }
    // The timber skids at South Bastion face the access strip.
    let stores = vec2(-296., 6965.);
    walk(art, stores, vec2(-191., 6965.), 10.);
    art.rect(stores, vec2(162., 106.), 0.078, 0x4c5959);
    for i in 0..5 {
        let p = stores + Vec2::X * (i as f32 - 2.) * 28.;
        art.rect(p, vec2(25., 89.), 0.093, 0x716853);
        for z in [-30., 30.] {
            for x in [-6., 0., 6.] {
                art.rect(
                    p + vec2(x, z),
                    vec2(5., 24.),
                    0.109,
                    tint(0x95825b, 0.95 + x * 0.018),
                );
            }
        }
    }
}

pub(super) fn prepared(p: Vec2) -> bool {
    let north_walk =
        (-741.0..-300.).contains(&p.y) && (p.x - (p.y + 340.) * 0.31 + 320.).abs() < 37.;
    let point = p.x.abs() < 900. && (7540.0..8400.).contains(&p.y.abs());
    // Leave the exposed crests to the rock, sloping into the fields below.
    let crest =
        p.y.abs() > 8910. && p.x.abs() > 3100. && p.y.abs() > 9170. + 260. * (p.x * 0.0021).sin();
    landings::reserved(p)
        || eastgate::reserved(p)
        || north_walk
        || point
        || crest
        || (p.x.abs() < 158. && p.y.abs() < 90.)
        || ((-340.0..-49.).contains(&p.x) && (-315.0..0.).contains(&p.y))
        || ((-240.0..175.).contains(&p.x) && (p.y.abs() - 5200.).abs() < 116.)
        || (p.x.abs() < 390. && (p.y.abs() - 7000.).abs() < 105.)
}

// Exposed stone, peat, stubble and the waterlogged approaches are part
// of the terrain colour. Cross the rock beds with soft, staggered seams.
// Applying the same pigment to tree cover keeps a stand's edges continuous.
pub(super) fn heath(p: Vec2, mut colour: u32) -> u32 {
    for &(x, z, length, width, angle, ink) in &[
        // Stone ridges and eroded headlands.
        (-7760., -8670., 2270., 910., -0.38, 0x777984),
        (5050., -8710., 2330., 1040., 0.42, 0x786d6a),
        (7740., -9060., 1550., 720., -0.30, 0x797563),
        (8450., 8700., 1790., 1050., -0.74, 0x534c45),
        (3900., 8710., 2020., 850., 0.76, 0x656271),
        (-8620., 8080., 1850., 990., -0.66, 0x4f5949),
        (-260., -7650., 910., 450., 0.61, 0x7c776c),
        (350., 7780., 930., 420., 0.48, 0x575e57),
        // Trails, old orchards, long woods and gate saddles.
        (-4800., -7600., 1780., 1380., 0.41, 0x193d39),
        (8400., 1600., 1820., 1420., -0.38, 0x736436),
        (-4400., 8000., 1680., 1500., -0.48, 0x4b3c32),
        (-7120., 3600., 1830., 880., 1.41, 0x455331),
        (-7420., 1280., 1240., 570., 0.55, 0x657041),
        (-7660., -5830., 1530., 660., 0.23, 0x716254),
        (7590., 5700., 1460., 670., -0.09, 0x877456),
        (8240., -3920., 1480., 910., 0.42, 0x586644),
        // Island waterworks and the lanes beside the fields.
        (80., -4310., 1150., 385., 1.52, 0x54634c),
        (-380., 3500., 1450., 740., 0.72, 0x696737),
        (40., 4920., 710., 350., 1.47, 0x655136),
        (-5480., 4680., 1120., 380., -1.27, 0x91704b),
        (5200., 4650., 1070., 530., 1.18, 0x435b47),
        (-5530., -4970., 1050., 420., 0.56, 0x787567),
        (7750., -710., 740., 320., 0.38, 0x967e41),
        (-5250., 830., 1140., 690., 0.22, 0x554738),
        (5140., -650., 1350., 550., -0.12, 0x56545a),
    ] {
        let delta = p - vec2(x, z);
        if delta.abs().max_element() >= length {
            continue;
        }
        let local = Vec2::from_angle(-angle).rotate(delta) / vec2(length, width);
        let fade = blend(1. - local.length_squared());
        if fade > 0. {
            let bend = grain::pigment(p / 9600., 16, 16);
            let seams = grain::pigment((local + bend * 0.5) * 0.25, 16, 32);
            colour = mix(colour, ink, fade * (0.37 + 0.38 * seams + 0.22 * bend));
        }
    }
    colour
}

// Tie the wear to the depot's footprint. The public apron extends 115
// scenery metres from the track, with a street up the middle to the village.
fn yards(art: &mut Inlay<'_>) {
    for stop in &art.board.map.railway().stops {
        let district = &art.board.map.buildings[stop.id];
        let ink = match district.name {
            "Windrow" => 0xa58c60,
            "Granary Hill" => 0x77685a,
            "Barley Cross" => 0x897359,
            _ => continue,
        };
        let u = METRES / art.board.scale;
        let toward = (district.pos[1] - stop.at.y).signum();
        for sign in [-1., 1.] {
            let at = |x, y| (stop.at + vec2(sign * x, toward * y)) * u;
            let apron = [at(9., 112.), at(9., 204.), at(218., 168.), at(304., 112.)];
            art.quad(apron, 0.069, tint(ink, 0.85));
            art.quad(
                [at(10., 112.), at(10., 197.), at(218., 162.), at(289., 112.)],
                0.081,
                ink,
            );
            // Pale bay separators face the sheds. The worn ends taper back
            // from the level crossing to leave a turning space.
            for i in 0..6 {
                let x = 68. + i as f32 * 27.;
                let end = 177. - x * 0.16;
                art.strip(at(x, 114.), at(x, end), 1.2, 0.097, tint(ink, 1.31));
                if i < 5 {
                    art.strip(
                        at(x + 13., 119.),
                        at(x + 13., end - 5.),
                        7.5,
                        0.097,
                        tint(ink, 0.88),
                    );
                }
            }
        }
    }
}

// The market approaches use the two actual road directions in the atlas.
// The old circular scuffs extended onto untouched grass beside these turns.
fn approaches(art: &mut Inlay<'_>) {
    for sign in [-1., 1.] {
        for (x, z, ax, az, bx, bz, ink) in [
            (7600., 5800., 137., 0., -24., -139., 0x877863),
            (-7400., 5800., -91., 0., 18., -131., 0x7b705d),
            (5800., 4200., -134., 74., 144., 128., 0x7a7063),
            (-5200., 4600., -176., 96., 154., 77., 0x937858),
            (6600., 0., 18., 104., 139., 0., 0x7c6e59),
            (4000., 5200., -133., 0., 20., -105., 0x756950),
        ] {
            turn(
                art,
                vec2(x, z) * sign,
                vec2(ax, az) * sign,
                vec2(bx, bz) * sign,
                ink,
            );
        }
    }
    // Low grave slabs and a broken curved boundary beside the approach
    // to each hillside chapel. Leave the cultivated beds inside the town.
    for (cx, cz, angle, span) in [(6580., -6620., 0.81, 46.), (-6540., 6580., -1.18, 58.)] {
        let centre = vec2(cx, cz);
        let at = |x, z| centre + Vec2::from_angle(angle).rotate(vec2(x, z));
        let edge = |i| {
            let d = Vec2::from_angle(i as f32 * 0.225);
            at(d.x * span, d.y * 58.)
        };
        for i in -7..7 {
            if i != -4 && i != 3 {
                footing(art, edge(i), edge(i + 1));
            }
        }
        walk(art, at(-span, 0.), at(span - 5., 0.), 7.);
        for row in [-1., 1.] {
            for i in -3..=3 {
                let seed = pattern(ivec2(i, cz as i32 + row as i32));
                if byte(seed, 0) < 0.17 {
                    continue;
                }
                let x = i as f32 * 9.;
                art.strip(at(x, 11. * row), at(x, 24. * row), 5., 0.072, MORTAR);
                art.strip(
                    at(x, 12. * row),
                    at(x, 21. * row),
                    3.5,
                    0.09,
                    tint(LIMESTONE, 0.8 + byte(seed, 1) * 0.22),
                );
            }
        }
    }
}

#[test]
fn uplands_are_shaded_in_the_terrain_instead_of_painted_on_top() {
    let board = Board::new(0);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for p in [
        vec2(8450., 8700.),
        vec2(-7760., -8670.),
        vec2(5050., -8710.),
    ] {
        assert_ne!(heath(p, 0x837766), 0x837766, "missing rock tint at {p}");
        assert!(
            !land
                .points
                .iter()
                .any(|&v| (Vec3::from(v).xz() * METRES).distance(p) < 550.),
            "loose strips of paving on the hillside at {p}"
        );
    }
}

#[test]
fn processional_walk_clears_the_allotments_and_stops_at_the_railway() {
    let board = Board::new(0);
    let mut land = Batch::default();
    abbey(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let paving: Vec<_> = land
        .points
        .iter()
        .map(|&v| Vec3::from(v).xz() * METRES)
        .collect();
    // The east allotments at Saint Orra cover the old diagonal shortcut.
    for &p in &paving {
        assert!(
            !((-555.0..-480.).contains(&p.x) && (-715.0..-668.).contains(&p.y)),
            "walk crosses a vegetable bed at {p}"
        );
        assert!(
            (p.y + 340.).abs() >= 10.,
            "paving under the rail bed at {p}"
        );
    }
    for p in [
        vec2(-438., -730.),
        vec2(-320., -358.),
        vec2(-320., -322.),
        vec2(-58., -220.),
    ] {
        assert!(
            paving.iter().any(|v| v.distance(p) < 15.),
            "missing gate, crossing or apse at {p}"
        );
    }
}

#[test]
fn abbey_forecourt_and_processional_route_reach_saint_orra() {
    let board = Board::new(0);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    // Sample both banks of the road, the old cloister and the approach up to
    // the shrine's east gate. The rail itself is drawn separately.
    for p in [
        vec2(45., 45.),
        vec2(-60., -65.),
        vec2(-240., -224.),
        vec2(-540., -750.),
    ] {
        assert!(
            land.points.iter().any(|&v| {
                let v = Vec3::from(v);
                (v.xz() * METRES).distance(p) < 48.
            }),
            "no surviving paving at {p}"
        );
    }
}

#[test]
fn isle_column_has_a_graded_shoulder_and_low_verge_markers() {
    let board = Board::new(0);
    let site = vec2(-5940., -4325.);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let mut geo = Geometry::default();
    super::gateways(&board, &mut geo);
    let mut gravel = 0;
    let mut furniture = 0;
    for &[x, y, z] in land.points.iter().chain(&geo.land.points) {
        let q = vec2(x, z);
        let p = q * METRES;
        if p.distance(site) > 92. {
            continue;
        }
        let d = roads::connection(board.map, p).distance(p);
        let h = (y - board.surface(q)) * board.scale;
        if d > 4. && (0.145..0.31).contains(&h) {
            gravel += 1;
        }
        if d > 12. && (1.0..4.0).contains(&(h * METRES / board.scale)) {
            furniture += 1;
        }
    }
    assert!(
        gravel > 50 && furniture > 12,
        "gravel {gravel}, markers {furniture}"
    );
}

fn coldwatch_axes() -> (Vec2, Vec2, Vec2) {
    let p = vec2(-5800., -4200.);
    let q = vec2(-5840., -3_622.222_2);
    let u = vec2(1800., 1600.).normalize();
    let v = (q - vec2(-6_034.285_6, -4960.)).normalize();
    (p + u * ((q - p).perp_dot(v) / u.perp_dot(v)), u, v)
}

fn coldwatch(art: &mut Inlay<'_>) {
    let (p, u, v) = coldwatch_axes();
    let half = roads::LOCAL_PAVEMENT * 0.5 * METRES / art.board.scale;
    super::basin::wheel_verge(art, p, u, 11., 0x938365);
    super::basin::wheel_verge(art, p, v, half, 0x978361);
    // Flare each mouth along the two intersecting road edges.
    for s in [-1., 1.] {
        for t in [-1., 1.] {
            let x = p + u.perp() * 11. * s;
            let y = p - v.perp() * half * t;
            let corner = x + u * ((y - x).perp_dot(v) / u.perp_dot(v));
            let arc = |i: i32| {
                let f = i as f32 / 12.;
                corner + u * t * 23. * (1. - f).powi(2) + v * s * 18. * f * f
            };
            for i in 0..12 {
                let (a, b) = (arc(i), arc(i + 1));
                art.quad([corner, a, b, corner], 0.193, 0x716856);
                art.strip(a, b, 0.88, 0.201, 0xac976e);
            }
        }
    }
}

fn coldwatch_stones(board: &Board, land: &mut Batch) {
    let (p, u, v) = coldwatch_axes();
    for s in [-1., 1.] {
        for i in 0..4 {
            let q = p + (v * (42. + i as f32 * 8.) - v.perp() * 15.) * s;
            let at = |h| point(q, board.surface(q / METRES) * METRES + h) / METRES;
            land.taper(
                at(-0.5),
                0.74 / METRES,
                0.56 / METRES,
                2.45 / METRES,
                6,
                LIMESTONE,
            );
            land.taper(
                at(1.95),
                0.6 / METRES,
                0.58 / METRES,
                0.29 / METRES,
                6,
                SLATE,
            );
        }
        let q = p + (u * 42. - u.perp() * 19.) * s;
        let base = point(q, board.surface(q / METRES) * METRES);
        land.block(
            (base + Vec3::Y * 2.) / METRES,
            vec3(0.53, 5., 0.53) / METRES,
            0x674733,
        );
        for (a, h) in [(u, 4.), (v, 2.85)] {
            industry::beam(
                land,
                base + point(-a, h),
                base + point(a * 4., h),
                0.48,
                0.91,
                LIMESTONE,
            );
        }
    }
}

#[test]
fn granary_inside_bend_stays_clear_of_the_pasture_fence() {
    let b = Board::new(0);
    let mut land = Batch::default();
    let corner = vec2(5200., -4600.);
    turn(
        &mut Inlay {
            board: &b,
            land: &mut land,
        },
        corner,
        vec2(176., -96.),
        vec2(-154., -77.),
        0x937858,
    );
    let reach = land
        .points
        .iter()
        .map(|v| {
            let p = Vec3::from(*v).xz() * METRES;
            p.distance(roads::connection(b.map, p))
        })
        .fold(0.0, f32::max);
    assert!(
        (12.0..17.0).contains(&reach),
        "turn reaches {reach} m from either highway"
    );
}
