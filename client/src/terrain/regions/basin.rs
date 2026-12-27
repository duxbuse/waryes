//! Graded deposits on the open-pit railway. Leave the height field, track
//! centrelines, crossings and industrial lots in their surveyed positions.
use super::*;
use woods::{byte, pattern};

const CINDER: u32 = 0x494041;
const OXIDE: u32 = 0x965136;
const LIME: u32 = 0xbb9d75;

pub(super) fn prepared(p: Vec2) -> bool {
    let blackslag = (p.x + 1380.).abs() < 640. && (p.y + 1680.).abs() < 275.;
    let pit = (p.y.abs() - 6610.).abs() < 325. && p.x.abs() < 755.;
    let cutting = (p.x + 5820.).abs() < 230. && (p.y + 3560.).abs() < 665.;
    let crest = p.y.abs() > 7750. && (p.x + 800.).abs() < 2830.;
    blackslag || pit || cutting || crest || (p.x.abs() < 440. && p.y.abs() < 360.)
}

fn falloff(p: Vec2, centre: Vec2, radii: Vec2) -> f32 {
    blend(1.32 - ((p - centre) / radii).length())
}

pub(super) fn heath(p: Vec2, colour: u32) -> u32 {
    // Cool balsam pockets along the Sawtooth trail, rust downs in the
    // southwest and a drier, darker belt below Basalt Dam.
    let stand = grain::pigment(p / 12300., 32, 16);
    let downs = falloff(p, vec2(-3900., 8200.), vec2(1800., 940.)).max(falloff(
        p,
        vec2(-8650., 500.),
        vec2(1100., 1560.),
    ));
    let firs = falloff(p, vec2(7900., -7400.), vec2(1700., 1760.)).max(falloff(
        p,
        vec2(-4960., -7100.),
        vec2(1620., 1120.),
    ));
    let dark = falloff(p, vec2(5050., 7380.), vec2(2600., 1560.));
    let umber = mix(colour, 0x8c482e, downs * 0.62);
    let resin = mix(umber, 0x414d37, blend(0.28 + stand + firs * 0.65) * 0.74);
    tint(resin, 0.94 + stand * 0.18 - dark * 0.19)
}

pub(super) fn mineral(p: Vec2, shore: f32, mut colour: u32) -> u32 {
    let ridge = grain::pigment(p / 18800., 32, 64);
    let grain = grain::pigment(p / 19700., 128, 64);
    let warp = 138. * ridge + 80. * grain;
    let at = |x, y, rx, ry| falloff(p + Vec2::Y * warp, vec2(x, y), vec2(rx, ry));
    if shore.abs() < 420. {
        let shore_band = blend((285. + warp - shore.abs()) / 300.);
        let slag = blend((2930. + warp - p.x.abs()) / 860.) * blend((5080. - p.y.abs()) / 710.);
        let oxide = mix(0x58443a, 0x86543a, blend(0.52 + grain));
        let silt = mix(0x475044, 0x73694c, blend(0.47 + ridge + grain * 0.35));
        colour = mix(colour, mix(silt, oxide, slag), 0.74 * shore_band);
    }
    let dark = at(-150., -8000., 4150., 1870.).max(at(7550., 4200., 1920., 1240.));
    let iron = blend(0.48 + ridge * 1.43 - grain * 0.71);
    colour = mix(
        colour,
        mix(0x574642, 0x703f31, iron),
        dark * (0.38 + 0.37 * iron),
    );
    let chalk = at(-140., 7750., 1560., 1410.).max(at(4250., 3980., 1140., 1400.));
    colour = mix(colour, LIME, chalk * (0.35 + 0.42 * iron));
    let edge = at(-4850., -2500., 910., 850.)
        .max(at(-600., -6550., 860., 870.))
        .max(at(1550., -6900., 850., 700.));
    colour = mix(colour, 0x74543f, 0.42 * edge);
    // Ground the mill districts in the same cinder as their loading courts.
    // A little rust spreads along the west cut towards the iron shelf.
    let soot = at(-1350., -500., 1410., 1210.)
        .max(at(1370., 270., 1280., 1670.))
        .max(at(-6310., -1180., 1170., 1060.))
        .max(at(6340., 970., 1280., 980.));
    colour = mix(colour, mix(0x65524a, CINDER, iron), soot * 0.63);
    let slate = at(-5770., -3620., 680., 1360.)
        .max(at(-7330., -5280., 1110., 1010.))
        .max(at(2460., -7350., 1750., 730.));
    colour = mix(colour, mix(0x53474a, 0x7c523e, iron), slate * 0.69);
    let pasture = at(-7000., 4800., 970., 730.)
        .max(at(7000., -4800., 780., 1020.))
        .max(at(-3780., 3200., 950., 570.))
        .max(at(3800., -3250., 610., 1120.));
    let fallow = at(-8300., 8100., 710., 670.);
    colour = mix(colour, 0x647043, pasture * (0.61 + grain * 0.22));
    mix(colour, 0x8b6946, 0.52 * fallow)
}

// Work across the slope between two rock contours. Sample the terrain at
// either unpainted edge, including where it crosses the elevation grid.
fn grade(art: &mut Inlay<'_>, [a, b, c, d]: [Vec2; 4], inks: [Option<u32>; 2], lift: f32) {
    let board = art.board;
    let start = art.land.points.len();
    let left = (b - a).normalize().perp();
    let right = (c - d).normalize().perp();
    board.drape_surface([a, b, c, d].map(|v| v / METRES), lift, |tri| {
        if tri
            .iter()
            .any(|v| board.shore(v.xz()) < 0.1 || v.xz().abs().max_element() >= 50.)
        {
            return;
        }
        let shade = tri.map(|v| {
            let p = v.xz() * METRES;
            let l = (p - a).dot(left).abs();
            let r = (p - d).dot(right).abs();
            if l + r < 0.01 {
                return board.rim_colour(v.xz());
            }
            let [u, w] = inks.map(|ink| match ink {
                None => board.rim_colour(v.xz()),
                Some(rgb) => {
                    let weather = grain::pigment(p / 4700., 128, 128);
                    tint(board.hillshade(v.xz(), v.y, rgb), 0.99 + weather * 0.23)
                }
            });
            mix(u, w, l / (l + r))
        });
        let normals = tri.map(|v| {
            let g = board.gradient(v.xz());
            vec3(-g.x, 1., -g.y).normalize()
        });
        art.land.shaded_tri(tri, shade, normals);
    });
    art.land.pasture(start);
}

// A scalloped seam with the broadest part in the middle.
fn seam(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, ink: u32, lift: f32) {
    let lateral = (b - a).normalize().perp();
    let n = (a.distance(b) / width.max(28.) * 1.65)
        .ceil()
        .clamp(5., 22.) as usize;
    let section = |i: usize| {
        let t = i as f32 / n as f32;
        let p = a.lerp(b, t);
        let seed = pattern(p.as_ivec2());
        let r = (t * (1. - t)).sqrt() * width;
        let mid = p + lateral * (byte(seed, 0) - 0.5) * 0.37 * r;
        [
            mid - lateral * r * (0.68 + 0.6 * byte(seed, 1)),
            mid,
            mid + lateral * r * (0.66 + 0.7 * byte(seed, 2)),
        ]
    };
    for i in 0..n {
        let (p, q) = (section(i), section(i + 1));
        for side in [0, 2] {
            grade(art, [p[side], q[side], q[1], p[1]], [None, Some(ink)], lift);
        }
    }
}

fn normal(points: &[Vec2], i: usize) -> Vec2 {
    let prior = points[i.saturating_sub(1)];
    let next = points[(i + 1).min(points.len() - 1)];
    (next - prior).normalize().perp()
}

// Eroded cuts. The lee side is short and dark, the sunlit rim breaks
// into a broader fan of loose rock. Both ends feather down into the grade.
fn ledge(art: &mut Inlay<'_>, path: &[Vec2], width: f32, [face, lip, rock]: [u32; 3], lift: f32) {
    let section = |i: usize| {
        let p = path[i];
        let key = pattern(p.as_ivec2());
        let end = i.min(path.len() - 1 - i) as f32;
        let flank = normal(path, i) * width * (0.74 + 0.49 * byte(key, 0)) * (end * 0.64).min(1.);
        [
            p - flank * (0.39 + 0.24 * byte(key, 2)),
            p - flank * 0.14,
            p + flank * (0.04 + byte(key, 1) * 0.11),
            p + flank * (0.18 + byte(key, 3) * 0.18),
            p + flank * 0.56,
        ]
    };
    let tones = [None, Some(face), Some(lip), Some(rock), None];
    for i in 0..path.len() - 1 {
        let (a, b) = (section(i), section(i + 1));
        for j in 0..4 {
            grade(
                art,
                [a[j], b[j], b[j + 1], a[j + 1]],
                [tones[j], tones[j + 1]],
                lift,
            );
        }
    }
}

// The gravel and the wheel tracks use the same section at every bend.
fn haul_track(art: &mut Inlay<'_>, path: &[Vec2], width: f32, lift: f32, ink: u32) {
    let side = |i: usize| normal(path, i) * (width * 0.5);
    for (i, &[a, b]) in path.array_windows().enumerate() {
        let (p, q) = (side(i), side(i + 1));
        art.quad([a - p, a + p, b + q, b - q], lift, ink);
    }
}

fn ruts(art: &mut Inlay<'_>, points: &[Vec2], ink: u32) {
    for i in 0..points.len() - 1 {
        let at = |k: usize, d| points[k] + normal(points, k) * d;
        for d in [-1.6, 1.6] {
            art.strip(at(i, d), at(i + 1, d), 1.15, 0.132, ink);
        }
    }
}

fn ring(art: &mut Inlay<'_>, centre: Vec2, inner: f32, outer: f32, lift: f32, ink: u32) {
    let at = |i: i32, r: f32| centre + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 32.) * r;
    for i in 0..32 {
        art.quad(
            [
                at(i, inner),
                at(i, outer),
                at(i + 1, outer),
                at(i + 1, inner),
            ],
            lift,
            ink,
        );
    }
}

// The circular gas holder south of the scales has been dismantled. A
// segmented plinth and the disconnected pipe trench survive in the yard.
fn gas_holder(art: &mut Inlay<'_>) {
    let centre = vec2(136., 112.);
    seam(art, vec2(-35., 100.), vec2(327., 142.), 211., CINDER, 0.067);
    let drive = [
        vec2(24., 7.),
        vec2(45., 30.),
        vec2(59., 66.),
        vec2(66., 105.),
        vec2(79., 137.),
        vec2(111., 161.),
        vec2(161., 170.),
        vec2(206., 160.),
        vec2(252., 135.),
    ];
    haul_track(art, &drive, 12., 0.076, 0x826d58);
    ruts(art, &drive, 0x665343);
    for (inner, outer, colour) in [
        (0., 27., 0x645249),
        (27., 29., 0x443836),
        (29., 33., 0x9b8066),
        (33., 38., 0x705d51),
        (38., 39.5, 0x514448),
    ] {
        ring(art, centre, inner, outer, 0.092, colour);
    }
    for i in 0..16 {
        let axis = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8);
        let p = centre + axis * 36.;
        art.strip(p - axis * 3.3, p + axis * 3.3, 6., 0.103, 0x4f413c);
        if i != 3 && i != 7 && i != 14 {
            art.strip(p - axis * 2.4, p + axis * 2.4, 4.5, 0.114, 0xb39472);
        }
    }
    let pipe = [vec2(146., 112.), vec2(247., 112.), vec2(329., 91.)];
    haul_track(art, &pipe, 5.8, 0.121, 0x4d4341);
    haul_track(art, &pipe, 2.3, 0.127, 0x85604a);
    for p in pipe {
        art.rect(p, Vec2::splat(9.), 0.129, 0x997963);
        art.rect(p, Vec2::splat(6.), 0.134, 0x433a3a);
    }
}

fn crossing(art: &mut Inlay<'_>) {
    let junction = vec2(-30., 0.);
    // Reduce the bare gap on both sides of the rail crossing. The tan
    // haul-road dust reaches the rail ballast but leaves the sleepers clear.
    for (a, b, width, colour, lift) in [
        (vec2(-370., 6.), vec2(530., -5.), 85., 0x74604f, 0.061),
        (vec2(-430., 345.), vec2(420., -503.), 63., 0x5e5149, 0.068),
        (vec2(-110., -23.), vec2(47., -34.), 46., CINDER, 0.077),
        (vec2(-174., 63.), vec2(-54., 25.), 27., OXIDE, 0.083),
        (vec2(226., -194.), vec2(311., -209.), 41., CINDER, 0.077),
        (vec2(-155., -112.), vec2(180., -207.), 74., OXIDE, 0.064),
        (vec2(336., 162.), vec2(475., 87.), 71., LIME, 0.064),
    ] {
        seam(art, a, b, width, colour, lift);
    }
    gas_holder(art);
    // A battered lay-by on the inside of the turn, with the surviving
    // weighbridge pit, gutter and offset warehouse foundations.
    let apron = [
        vec2(-88., 0.),
        vec2(299., 0.),
        vec2(223., -65.),
        vec2(58., -65.),
    ];
    art.quad(apron, 0.087, 0x756151);
    art.quad(
        [
            vec2(-55., -4.),
            vec2(280., -4.),
            vec2(218., -55.),
            vec2(49., -55.),
        ],
        0.092,
        0x655952,
    );
    art.strip(vec2(59., -58.), vec2(224., -58.), 2.3, 0.102, 0x4a3d36);
    // Surviving trench drains and faded bay lines.
    for i in 0..4 {
        let a = vec2(162. + i as f32 * 15., -49.);
        art.strip(a, a + vec2(8., 14.), 0.87, 0.107, 0xb79260);
    }
    for i in 0..8 {
        let a = vec2(67. + i as f32 * 20., -57.);
        art.strip(a, a + Vec2::X * 7., 1.9, 0.116, 0x373538);
    }
    seam(
        art,
        vec2(125., -170.),
        vec2(365., -136.),
        94.,
        CINDER,
        0.083,
    );
    art.quad(
        [
            vec2(185., -170.),
            vec2(271., -203.),
            vec2(341., -190.),
            vec2(335., -126.),
        ],
        0.092,
        0x756457,
    );
    art.strip(vec2(235., -174.), vec2(235., -142.), 2.9, 0.107, 0x524640);
    art.strip(vec2(236., -142.), vec2(305., -138.), 3.8, 0.107, 0x544647);
    art.strip(vec2(240., -196.), vec2(329., -187.), 6.1, 0.107, 0x6b594c);
    for (centre, size) in [
        (vec2(102., -29.), vec2(64., 17.)),
        (vec2(271., -162.), vec2(57., 32.)),
    ] {
        art.rect(centre, size, 0.104, 0x544844);
        let left = centre - size * 0.5;
        let step = (size.x - 3.) / 5.;
        for i in 0..5 {
            let c = left + vec2(1.5 + (i as f32 + 0.5) * step, size.y * 0.5);
            art.rect(
                c,
                vec2(step - 0.65, size.y - 3.),
                0.113,
                tint(0x857465, 0.91 + 0.03 * (i % 3) as f32),
            );
        }
    }
    for side in [-1., 1.] {
        let y = -29. + side * 6.;
        art.strip(vec2(63., y), vec2(141., y), 1.25, 0.121, 0xbc8d53);
    }
    ruts(
        art,
        &[
            junction,
            vec2(20., -20.),
            vec2(60., -28.),
            vec2(145., -28.),
            vec2(206., -12.),
            vec2(241., 0.),
        ],
        0x514742,
    );
    ruts(
        art,
        &[
            vec2(110., -144.),
            vec2(150., -162.),
            vec2(226., -166.),
            vec2(272., -160.),
        ],
        0x6b5143,
    );
    ruts(
        art,
        &[
            vec2(-132., 0.),
            vec2(-92., 11.),
            vec2(-74., 24.),
            vec2(-81., 51.),
        ],
        0x5e4436,
    );
}

fn verges(art: &mut Inlay<'_>) {
    let board = art.board;
    let units = METRES / board.scale;
    // The main road already has its own gravel edge. Keep a narrow band
    // on service tracks, below the lip of the woodland floor.
    for &line in &board.map.secondary_roads {
        let [a, b] = line.map(|p| Vec2::from(p) * units);
        let mid = a.midpoint(b);
        let wood = mid.x.abs() > 3500. || mid.y.abs() > 6400.;
        let mill = mid.y.abs() < 2300. && mid.x.abs() < 3000.;
        if wood || mill {
            art.strip(a, b, 9., 0.114, if wood { 0x947e65 } else { 0x716050 });
        }
    }
    // In the works the ore collects on the shoulder of the track bed.
    for path in board.map.railway().paths() {
        for &[a, b] in path.array_windows() {
            let [a, b] = [a, b].map(|p| p * units);
            let mid = a.midpoint(b);
            if mid.y.abs() < 2300. || mid.distance(vec2(-4800., 3240.)) < 550. {
                art.strip(a, b, 19., 0.086, 0x574944);
            }
        }
    }
}

fn west_cut(art: &mut Inlay<'_>) {
    // Red Hill highway, between the sparse outliers and the main wood.
    let at = |z: f32, offset: f32| vec2(-6200. + (z + 6600.) / 8. + offset, z);
    let stone = [0x433c3b, 0xa08165, 0x746156];
    let outer = [
        (-4160., -87.),
        (-4070., -78.),
        (-4015., -111.),
        (-3920., -141.),
        (-3820., -133.),
        (-3700., -94.),
        (-3620., -88.),
        (-3575., -101.),
        (-3520., -85.),
        (-3460., -73.),
        (-3380., -98.),
        (-3200., -133.),
        (-3120., -112.),
        (-3060., -58.),
    ]
    .map(|(z, x)| at(z, x));
    ledge(art, &outer, 61., stone, 0.079);
    let inner = [
        (-3890., -66.),
        (-3740., -54.),
        (-3680., -42.),
        (-3640., -42.),
        (-3550., -56.),
        (-3500., -44.),
        (-3440., -39.),
        (-3350., -46.),
        (-3210., -69.),
        (-3170., -77.),
    ]
    .map(|(z, x)| at(z, x));
    ledge(art, &inner, 29., stone, 0.089);
    // Broken lengths of runoff gutter beside the cut, with pale silt
    // carried away from the edge at each of the two outlets.
    for (z, end) in [(-3840., -3640.), (-3620., -3320.), (-3312., -3120.)] {
        let [a, b] = [z, end].map(|y| at(y, -21.));
        art.strip(a, b, 4.4, 0.108, 0x574c43);
        art.strip(a + Vec2::X * 2., b + Vec2::X * 2., 1.3, 0.117, 0xa18870);
    }
    for z in [-3640., -3320.] {
        seam(art, at(z - 124., 40.), at(z + 100., 134.), 56., LIME, 0.071);
        art.strip(at(z, -10.), at(z, -25.), 5., 0.123, 0x453f3a);
    }
}

fn blackslag_quay(art: &mut Inlay<'_>) {
    // The stockyards share a cinder hardstanding behind the lake. Follow
    // the bend of the bank at its low point, well back from the water.
    let haul = [
        vec2(-1652., -1525.),
        vec2(-1652., -1697.),
        vec2(-1644., -1718.),
        vec2(-1623., -1730.),
        vec2(-1380., -1740.),
        vec2(-1300., -1715.),
        vec2(-1090., -1624.),
        vec2(-929., -1534.),
        vec2(-916., -1515.),
        vec2(-912., -1464.),
        vec2(-920., -1444.),
        vec2(-944., -1432.),
    ];
    haul_track(art, &haul, 17., 0.081, 0x745f51);
    ruts(art, &haul, 0x53463c);
    // West stockpile. Three stained, walled bins share a loading aisle.
    let yard = vec2(-1555., -1666.);
    art.rect(yard, vec2(182., 117.), 0.069, 0x7d6856);
    for i in 0..3 {
        let key = pattern(ivec2(8, i));
        let p = yard + vec2(-47. + i as f32 * 51., -25.);
        let left = p - Vec2::X * 20.;
        let right = p + Vec2::X * 20.;
        for edge in [left, right] {
            art.strip(edge, edge + Vec2::Y * 72., 4.4, 0.096, 0x483f39);
            art.strip(edge, edge + Vec2::Y * 72., 2.3, 0.111, 0xad947a);
        }
        art.strip(
            left + Vec2::Y * 72.,
            right + Vec2::Y * 72.,
            4.,
            0.099,
            0x655753,
        );
        let pile = [
            p - Vec2::Y * (7. + byte(key, 1) * 22.),
            p + vec2(4., 12.),
            p + vec2(-2., 33.),
            p + vec2(1., 49.),
            p + vec2(-6., 68.),
        ];
        let pigment = if i == 1 { OXIDE } else { CINDER };
        ledge(
            art,
            &pile,
            29.,
            [tint(pigment, 0.73), tint(pigment, 1.35), pigment],
            0.09,
        );
    }
    // Two empty derrick bases on the dry side of the old quay. Leave
    // space between the turntable tracks and the cinder haul path.
    for p in [vec2(-1535., -1765.), vec2(-1230., -1713.)] {
        art.rect(p, Vec2::splat(34.), 0.088, 0x796859);
        ring(art, p, 0., 11., 0.097, 0x5a4f4b);
        ring(art, p, 11., 14., 0.104, 0xb49a79);
        art.rect(p, Vec2::splat(9.), 0.114, 0x393338);
    }
    let turn = vec2(-914., -1520.);
    ring(art, turn, 0., 24., 0.085, 0x836c56);
    ring(art, turn, 10., 13., 0.102, 0x655348);
    ring(art, turn, 16., 17.3, 0.114, 0x6e594d);
    // Retaining wall follows the bend above the terraces.
    let wall = [
        vec2(-1440., -1765.),
        vec2(-1380., -1767.),
        vec2(-1254., -1725.),
    ];
    for &[a, b] in wall.array_windows() {
        art.strip(a, b, 5.2, 0.094, 0x4b3f39);
        art.strip(a, b, 2.6, 0.105, 0xa28466);
    }
}

fn freight_yards(art: &mut Inlay<'_>) {
    // South shunting yard. Bridge the unpaved gaps beside Blackslag and
    // carry the ore stain along the street to the gantry.
    art.quad(
        [
            vec2(-1935., -294.),
            vec2(-1300., -294.),
            vec2(-1360., -232.),
            vec2(-1898., -232.),
        ],
        0.081,
        0x716053,
    );
    let access = [
        vec2(-1651., -404.),
        vec2(-1651., -260.),
        vec2(-1646., -173.),
        vec2(-1619., -136.),
        vec2(-1595., -130.),
    ];
    haul_track(art, &access, 24., 0.084, 0x615047);
    for (x, z, w, d) in [
        (-1724., -482., 117., 93.),
        (-1486., -406., 140., 60.),
        (-1540., -220., 184., 110.),
    ] {
        let p = vec2(x, z);
        art.rect(p, vec2(w, d), 0.071, 0x64514c);
        for side in [-1., 1.] {
            let a = p + vec2((w * 0.5 - 5.) * side, -d * 0.45);
            art.strip(a, a + Vec2::Y * d * 0.9, 2., 0.122, 0x967452);
        }
    }
    ruts(
        art,
        &[
            vec2(-1760., -247.),
            vec2(-1700., -239.),
            vec2(-1670., -217.),
            vec2(-1650., -128.),
        ],
        0x4a423f,
    );
    for (p, colour) in [
        (vec2(-4820., -1652.), CINDER),
        (vec2(-4880., 3244.), LIME),
        (vec2(6450., 1283.), 0x626265),
        (vec2(4740., 2348.), OXIDE),
    ] {
        seam(
            art,
            p - vec2(320., 62.),
            p + vec2(305., 30.),
            178.,
            colour,
            0.071,
        );
    }
    // Long loading bays beside the platform retain only broken edge paint.
    for i in 0..7 {
        let point = vec2(-1900. + i as f32 * 27., -264.);
        art.strip(point, point + vec2(-9., 21.), 1.35, 0.107, 0xbb9a64);
    }
    let turn = [
        vec2(5190., 1393.),
        vec2(5120., 1460.),
        vec2(5015., 1700.),
        vec2(4920., 1760.),
    ];
    haul_track(art, &turn, 13., 0.076, 0x88705a);
    ruts(art, &turn, 0x6b513c);
}

// Cut back the rock in stepped arcs. Each bench narrows at the end of the
// haul road, where the next ramp starts. The dark face and sunlit lip are
// paint alone, so the pit stays as traversable as the adjacent shoulders.
fn quarry(art: &mut Inlay<'_>, north: bool) {
    let (centre, axis, rock, lip, face, levels) = if north {
        (
            vec2(88., -6660.),
            vec2(1., 1.),
            0x755346,
            0xab8060,
            0x48393a,
            4,
        )
    } else {
        (
            vec2(-249., 6640.),
            vec2(-1.21, -0.96),
            0xa78462,
            0xcfb482,
            0x72533e,
            3,
        )
    };
    let rim = [
        vec2(-228., 149.),
        vec2(-296., 136.),
        vec2(-356., 76.),
        vec2(-379., 6.),
        vec2(-348., -57.),
        vec2(-261., -121.),
        vec2(-214., -128.),
        vec2(-137., -161.),
        vec2(38., -173.),
        vec2(97., -151.),
        vec2(195., -140.),
        vec2(273., -108.),
        vec2(321., -43.),
        vec2(346., -21.),
        vec2(344., 49.),
        vec2(269., 116.),
        vec2(209., 135.),
        vec2(74., 164.),
        vec2(-28., 153.),
    ];
    let local = |p: Vec2| centre + axis * p;
    let floor = if north {
        vec2(-29., -35.)
    } else {
        vec2(76., -15.)
    };
    // The north face breaks off before the firs. At South Shaft the
    // limestone seam turns back on itself close to the old freight lane.
    for level in 0..levels {
        let begin = if north { [0, 1, 1, 3][level] } else { level };
        let end = if north {
            [15, 14, 12, 11][level]
        } else {
            [18, 15, 13][level]
        };
        let path: Vec<_> = (begin..=end)
            .map(|i| {
                let p = rim[i];
                let shift = if north {
                    vec2(-p.x.max(0.) * 0.22, 0.)
                } else {
                    vec2(-p.y * 0.36, p.x * 0.09)
                };
                let key = pattern(ivec2(i as i32, level as i32));
                let inset = (level as f32 + byte(key, 0) * 0.34) * 0.17;
                local((p + shift).lerp(floor, inset) + vec2(0., 11. * (byte(key, 1) - 0.5)))
            })
            .collect();
        let width = if north { 29. } else { 34. } - level as f32 * 2.;
        ledge(
            art,
            &path,
            width,
            [face, lip, rock],
            0.079 + level as f32 * 0.006,
        );
    }
    // Loose spoil on the floor is heaped in short piles. Give each a
    // different ridge line and let the haul track curl round the open end.
    let area = local(floor);
    seam(
        art,
        area - vec2(174., 2.),
        area + vec2(170., 19.),
        134.,
        face,
        0.068,
    );
    for (x, z, length, width) in [
        (-82., -29., 103., 23.),
        (-53., -1., 121., 30.),
        (-34., 32., 71., 19.),
    ] {
        let path: [_; 7] = std::array::from_fn(|i| {
            let seed = pattern(ivec2(x as i32, i as i32));
            local(
                floor
                    + vec2(
                        x + i as f32 * length / 6.,
                        z - i as f32 * 1.8 + 5. * byte(seed, 1),
                    ),
            )
        });
        ledge(
            art,
            &path,
            width,
            [tint(face, 0.8), mix(lip, rock, 0.37), face],
            0.104,
        );
    }
    let junction = vec2(0., if north { -6400. } else { 6400. });
    let bay = local(vec2(-148., 209.));
    art.rect(bay, vec2(95., 35.), 0.091, rock);
    for i in 0..4 {
        let start = bay + vec2((i as f32 - 1.5) * 19., -13.);
        art.strip(start, start + vec2(7., 22.), 1.4, 0.101, lip);
    }
    let ramp = [
        junction,
        local(vec2(-98., 212.)),
        local(vec2(-94., 177.)),
        local(vec2(-66., 126.)),
        local(vec2(-25., 85.)),
        local(floor + vec2(70., 49.)),
        local(floor + vec2(91., 28.)),
        local(floor + vec2(95., -5.)),
    ];
    haul_track(art, &ramp, 14., 0.111, mix(rock, lip, 0.25));
    ruts(art, &ramp, mix(face, rock, 0.36));
}

fn ridges(art: &mut Inlay<'_>) {
    // The long broken shelves follow the northern rim. In the south
    // pale scree spills down to the quarry along branching gullies.
    let ridge = [
        (-2710., -8740.),
        (-2230., -8580.),
        (-1910., -8580.),
        (-1680., -8410.),
        (-1230., -8270.),
        (-1020., -8110.),
        (-740., -8080.),
        (-460., -8160.),
        (-270., -8170.),
        (20., -8410.),
        (260., -8520.),
        (760., -8570.),
    ]
    .map(|(x, z)| vec2(x, z));
    ledge(art, &ridge, 194., [0x44393b, 0x955f43, 0x765040], 0.065);
    let shelf = [
        (-1570., -8040.),
        (-1180., -7920.),
        (-870., -7780.),
        (-560., -7840.),
        (-270., -7850.),
        (-40., -7920.),
        (300., -8260.),
    ]
    .map(|(x, z)| vec2(x, z));
    ledge(art, &shelf, 117., [CINDER, 0x92634b, 0x705749], 0.067);
    for (x, z, lift) in [
        (-1270., 7410., 0.061),
        (-290., 7040., 0.066),
        (730., 7270., 0.071),
    ] {
        seam(art, vec2(-380., 8560.), vec2(x, z), 218., LIME, lift);
    }
    seam(
        art,
        vec2(-230., -6390.),
        vec2(276., -6380.),
        124.,
        OXIDE,
        0.063,
    );
    seam(
        art,
        vec2(38., 6740.),
        vec2(-15., 6100.),
        143.,
        0x8f7356,
        0.064,
    );
    // Dry forks in the northeastern saddle and southeast alluvium.
    for (a, b) in [
        (vec2(3490., -8810.), vec2(3550., -7480.)),
        (vec2(3550., -7480.), vec2(3010., -6490.)),
        (vec2(3550., -7480.), vec2(3890., -6670.)),
        (vec2(-8100., 4910.), vec2(-9120., 4560.)),
        (vec2(-2360., -1580.), vec2(-3590., -1100.)),
        (vec2(3870., -3100.), vec2(3250., -3690.)),
        (vec2(-4150., 2890.), vec2(-3610., 3300.)),
    ] {
        seam(art, a, b, 117., 0x634d42, 0.069);
    }
    // Follow the toe of the scarp around Ore Crossing. Broken shelves
    // replace the radial fan that cut straight across the hollow.
    let scarp = [
        (4940., 4880.),
        (4650., 4740.),
        (4360., 4670.),
        (4110., 4380.),
        (4070., 4110.),
        (3900., 3930.),
        (3920., 3720.),
        (4230., 3410.),
    ]
    .map(|(x, z)| vec2(x, z));
    ledge(art, &scarp, 163., [0x796453, 0xc4ad86, LIME], 0.067);
    seam(
        art,
        vec2(4350., 4230.),
        vec2(4610., 3390.),
        147.,
        0x998064,
        0.074,
    );
}

fn farmland(art: &mut Inlay<'_>) {
    // The old plough furrows bend into the fallow hollow, stopping short
    // at the wash cutting across the western headland.
    for i in 0..9 {
        let p = vec2(-8620. + (i % 3) as f32 * 33., 7910. + i as f32 * 29.);
        let q = p + vec2(224., 47.);
        seam(art, p, q, 14., 0x704c2e, 0.061);
        seam(art, q, q + vec2(233., 119.), 17., 0x775337, 0.061);
    }
    seam(
        art,
        vec2(-8800., 8350.),
        vec2(-8450., 8250.),
        82.,
        0x604732,
        0.072,
    );
    seam(
        art,
        vec2(-8450., 8250.),
        vec2(-8160., 7820.),
        67.,
        0x70523d,
        0.072,
    );
    for (a, b, ink) in [
        (vec2(-7434., -5560.), vec2(-7410., -5270.), 0x999182),
        (vec2(-9600., -6610.), vec2(-8910., -6540.), 0x605043),
        (vec2(-5060., -6920.), vec2(-4690., -6730.), LIME),
        (vec2(6720., -4832.), vec2(6400., -4610.), 0x77523e),
        (vec2(6960., -4578.), vec2(7100., -4260.), 0x996946),
        (vec2(8790., 6760.), vec2(9810., 6670.), 0x848250),
    ] {
        seam(art, a, b, 132., ink, 0.077);
    }
}

pub(super) fn draw(art: &mut Inlay<'_>) {
    crossing(art);
    verges(art);
    west_cut(art);
    blackslag_quay(art);
    freight_yards(art);
    ridges(art);
    quarry(art, true);
    quarry(art, false);
    farmland(art);
}

#[test]
fn slag_and_silt_grade_into_each_other_along_the_bank() {
    for (p, step) in [
        (vec2(-2500., -1970.), Vec2::X),
        (vec2(820., 4800.), Vec2::Y),
    ] {
        let shade = |v| mineral(v, 50., 0xa47f63);
        for shift in [0, 8, 16] {
            let channel = |v| ((shade(v) >> shift) & 255) as i32;
            assert!((channel(p - step) - channel(p + step)).abs() <= 2, "{p}");
        }
    }
}

#[test]
fn blackslag_loading_yard_stays_on_the_dry_bank() {
    let board = Board::new(2);
    let mut land = Batch::default();
    blackslag_quay(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for tri in land.points.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|p| Vec3::from(p).xz());
        for p in [
            a,
            b,
            c,
            a.midpoint(b),
            b.midpoint(c),
            c.midpoint(a),
            (a + b + c) / 3.,
        ] {
            assert!(
                board.shore(p) > 0.,
                "stockyard enters water at {}",
                p * METRES
            );
        }
    }
}

#[test]
fn ore_crossing_both_pits_and_blackslag_have_ground_detail() {
    let board = Board::new(2);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for p in [
        vec2(-5900., -3520.), // blasted shoulder
        vec2(136., 112.),     // gas holder
        vec2(-914., -1520.),  // eastern turning circle
    ] {
        assert!(
            land.points
                .iter()
                .filter(|&&[x, _, z]| (vec2(x, z) * METRES).distance(p) < 36.)
                .count()
                > 24,
            "missing detail at {p}"
        );
    }
    for p in [
        Vec2::ZERO,
        vec2(0., -6400.),
        vec2(0., 6400.),
        vec2(88., -6660.),
        vec2(-249., 6640.),
        vec2(-1200., -1680.),
        vec2(-1728., -486.),
    ] {
        assert!(
            land.points
                .iter()
                .any(|&[x, _, z]| (vec2(x, z) * METRES).distance(p) < 120.),
            "bare at {p}"
        );
    }
}
