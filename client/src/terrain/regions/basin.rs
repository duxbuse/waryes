//! Graded deposits on the open-pit railway. Leave the height field, track
//! centrelines, crossings and industrial lots in their surveyed positions.
use super::*;
use woods::{byte, pattern};

mod cutting;
mod harvest;
pub(in crate::terrain) use cutting::ironstone;
pub(super) use cutting::red_hill;

const CINDER: u32 = 0x494041;
const OXIDE: u32 = 0x965136;
const LIME: u32 = 0xbb9d75;

pub(super) fn prepared(p: Vec2) -> bool {
    let blackslag = (p.x + 1380.).abs() < 640. && (p.y + 1680.).abs() < 275.;
    let pipe_yards =
        (2360.0..3260.0).contains(&p.x.abs()) && (10.0..58.0).contains(&(p.x.signum() * p.y));
    let pit = (p.y.abs() - 6610.).abs() < 325. && p.x.abs() < 755.;
    let cutting = (p.x + 5820.).abs() < 230. && (p.y + 3560.).abs() < 665.;
    let crest = p.y.abs() > 7750. && (p.x + 800.).abs() < 2830.;
    let washery = [vec2(-3592., 3080.), vec2(3550., -3082.)]
        .iter()
        .any(|&q| ((p - q).abs() / vec2(108., 141.)).max_element() < 1.);
    blackslag
        || pipe_yards
        || pit
        || washery
        || cutting
        || crest
        || (p.x.abs() < 440. && p.y.abs() < 360.)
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
    // Half-buried overburden reaches beyond the northern benches. The
    // refinery's pale aggregate yard contrasts with the west-bank slag.
    let north_cut = at(90., -6660., 680., 490.);
    colour = mix(
        colour,
        mix(0x452e2a, 0x924e2c, blend(0.5 + ridge * 1.7)),
        north_cut * 0.85,
    );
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
    let works = at(1370., 320., 890., 870.);
    colour = mix(colour, mix(0x817665, 0x696967, iron), works * 0.74);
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
pub(super) fn grade(
    art: &mut Inlay<'_>,
    [a, b, c, d]: [Vec2; 4],
    inks: [Option<u32>; 2],
    lift: f32,
) {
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
// surface detail over the same graded terraces used by the simulation.
fn quarry(art: &mut Inlay<'_>, north: bool) {
    let (centre, axis, rock, lip, face, levels) = if north {
        (
            vec2(88., -6660.),
            vec2(1., 1.),
            0x744a39,
            0xd09762,
            0x37282b,
            4,
        )
    } else {
        (
            vec2(-249., 6640.),
            vec2(-1.21, -0.96),
            0xa78462,
            0xeac088,
            0x543b31,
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
        let width = if north { 37. } else { 41. } - level as f32 * 2.;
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
    // Fork before the live headframe. The loading arc follows the mine
    // floor into the receiving bin, keeping both shafts clear of the ruts.
    let ramp = if north {
        [
            junction,
            vec2(-10., -6450.),
            vec2(-6., -6483.),
            vec2(22., -6534.),
            vec2(21., -6601.),
            vec2(47., -6643.),
            vec2(104., -6651.),
            vec2(157., -6682.),
            vec2(157., -6718.),
        ]
    } else {
        [
            junction,
            vec2(-15., 6442.),
            vec2(3., 6485.),
            vec2(5., 6546.),
            vec2(-25., 6593.),
            vec2(-57., 6624.),
            vec2(-66., 6683.),
            vec2(-73., 6716.),
            vec2(-105., 6725.),
        ]
    };
    haul_track(art, &ramp, 16., 0.111, mix(rock, lip, 0.25));
    ruts(art, &ramp, mix(face, rock, 0.36));
    if north {
        let spur = [
            ramp[4],
            vec2(-35., -6650.),
            vec2(-81., -6669.),
            vec2(-118., -6710.),
        ];
        haul_track(art, &spur, 15., 0.112, rock);
        ruts(art, &spur, face);
    }
}

// Scale houses and washery belts have the same dark loading strips as
// the quarries. Service lanes run on the outside of the conveyor supports.
fn washery_yards(art: &mut Inlay<'_>) {
    for (gate, bin, works) in [
        (
            vec2(-3800., 3200.),
            vec2(-3601., 3010.),
            vec2(-3582., 3150.),
        ),
        (
            vec2(3800., -3200.),
            vec2(3519., -3014.),
            vec2(3582., -3150.),
        ),
    ] {
        let side = bin.y.signum();
        let centre = bin.midpoint(works);
        let axis = Vec2::Y * side;
        for (w, h, ink) in [(178., 0.068, 0x514941), (164., 0.077, 0x937459)] {
            art.rect(centre, vec2(w, 238. + w * 0.1), h, ink);
        }
        for i in 0..4 {
            let x = side * (10. + i as f32 * 18.);
            let p = centre + vec2(x, 0.) - axis * 44.;
            art.rect(
                p,
                vec2(14., 61.),
                0.087,
                if i % 2 == 0 { 0x684e3f } else { 0x776458 },
            );
            art.strip(p - axis * 27., p + axis * 24., 1.9, 0.095, 0xc5ad8c);
        }
        let service = centre - Vec2::X * side * 57.;
        let track = [
            gate,
            gate + vec2(49., -9.) * side,
            vec2(service.x, works.y + 46. * side),
            service + Vec2::Y * 26. * side,
            service - Vec2::Y * 62. * side,
            bin,
        ];
        haul_track(art, &track, 16., 0.113, 0x977b61);
        ruts(art, &track, CINDER);
    }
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
    let (centre, axis) = pump_road();
    wheel_verge(
        art,
        centre,
        axis,
        roads::LOCAL_PAVEMENT * 0.5 * METRES / art.board.scale,
        0x91725b,
    );
    mill_approaches(art);
    iron_verges(art);
    slag_tip_tracks(art);
    west_cut(art);
    blackslag_quay(art);
    freight_yards(art);
    ridges(art);
    quarry(art, true);
    quarry(art, false);
    washery_yards(art);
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

// Round the bends but retain both surveyed mouths beneath the asphalt.
// Each cross-section carries two weathered wheel tracks, with the edges
// grading into the local sediment on either side.
fn worn_loop(art: &mut Inlay<'_>, route: &[Vec2], earth: u32) {
    let mut path = route.to_vec();
    for _ in 0..2 {
        let mut rounded = Vec::with_capacity(path.len() * 2);
        rounded.push(path[0]);
        for &[a, b] in path.array_windows() {
            rounded.extend([a.lerp(b, 0.26), a.lerp(b, 0.74)]);
        }
        rounded.push(*path.last().unwrap());
        path = rounded;
    }
    let section = |i: usize, side: f32| {
        let p = path[i];
        let key = pattern(p.round().as_ivec2());
        let width = 3.4 + byte(key, 2);
        let shoulder = width + 2.8 + 3.1 * byte(key, 0);
        let rut = 1.7 + 0.19 * byte(key, 3);
        let out = normal(&path, i) * side;
        [0., rut - 0.52, rut, rut + 0.52, width, shoulder].map(|d| p + out * d)
    };
    for (i, [p, _]) in path.array_windows().enumerate() {
        let stain = byte(pattern(p.as_ivec2()), 1);
        let track = mix(earth, 0x4c3f37, 0.33 + stain * 0.44);
        let tones = [
            Some(tint(earth, 1.06)),
            Some(earth),
            Some(track),
            Some(earth),
            Some(tint(earth, 0.93)),
            None,
        ];
        for sign in [-1., 1.] {
            let (a, b) = (section(i, sign), section(i + 1, sign));
            for j in 0..5 {
                grade(
                    art,
                    [a[j], b[j], b[j + 1], a[j + 1]],
                    [tones[j], tones[j + 1]],
                    0.155,
                );
            }
        }
    }
}

// The ore trucks peel off the main route and turn behind the pipe racks.
// Keep a broad dusty fan at each entrance, with one dark pair of ruts.
fn mill_approaches(art: &mut Inlay<'_>) {
    for sign in [-1., 1.] {
        let at = |x, z| vec2(x, z) * sign;
        for side in [-1., 1.] {
            let shoulder = |i: i32, outside: bool| {
                let x = 2190. + i as f32 * 15.;
                let key = pattern(ivec2(x as i32, (side + 2. * sign) as i32));
                let edge = if outside {
                    14. + byte(key, 1) * 6.
                } else {
                    10.
                };
                at(x, side * edge)
            };
            for i in 0..78 {
                let a = shoulder(i, true);
                let b = shoulder(i + 1, true);
                let seed = pattern(a.as_ivec2());
                let shade = mix(0x63514a, 0xa07b58, byte(seed, 2));
                grade(
                    art,
                    [a, b, shoulder(i + 1, false), shoulder(i, false)],
                    [None, Some(shade)],
                    0.148,
                );
                for k in 0..3 {
                    let p = a.lerp(b, byte(seed, k)) - vec2(0., 2. * side * sign);
                    art.strip(
                        p,
                        p + at(1.8 + 2.1 * byte(seed, 1), side * 0.42),
                        0.63,
                        0.153,
                        tint(shade, 0.79),
                    );
                }
            }
        }
        for (start, count) in industry::PIPE_RUNS {
            let end = start + count as f32 * industry::SUPPORT_PITCH;
            let bend = (end - start) * 0.32;
            seam(
                art,
                at(start - 50., 28.),
                at(end + 57., 35.),
                61.,
                CINDER,
                0.116,
            );
            seam(
                art,
                at(start - 38., -15.),
                at(end + 28., -54.),
                63.,
                OXIDE,
                0.113,
            );
            let track = [
                at(start - 21., 6.),
                at(start - 18., 23.),
                at(start - 12., 38.),
                at(start + 7., 46.),
                at(start + bend, 48.),
                at(end - 20., 45.),
                at(end, 42.),
                at(end + 12., 36.),
                at(end + 17., 23.),
                at(end + 18., 7.),
            ];
            worn_loop(art, &track, 0x9f7451);
            for i in 0..=count {
                let p = at(start + i as f32 * industry::SUPPORT_PITCH, 31.);
                art.rect(p, vec2(6., 10.), 0.136, 0x534942);
                art.rect(p, vec2(5., 8.8), 0.147, 0x988371);
            }
        }
    }
}

#[test]
fn red_hill_has_broken_stone_on_both_sides_clear_of_the_haul_routes() {
    let board = Board::new(2);
    let mut geo = Geometry::default();
    gateways(&board, &mut geo);
    let mut flanks = [0; 2];
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        let delta = p * METRES - vec2(-5472., -1695.);
        if delta.length() < 95. && (y - board.surface(p)) * METRES > 0.8 {
            assert!(board.clear_roadside(p, 0.), "at {}", p * METRES);
            flanks[usize::from(delta.y > delta.x * 9. / 11.)] += 1;
        }
    }
    assert!(flanks.into_iter().all(|n| n > 20), "{flanks:?}");
}

#[test]
fn slag_shoulders_follow_the_red_hill_turn_and_ore_yard_grades() {
    let board = Board::new(2);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for sign in [-1., 1.] {
        for point in [vec2(5470., 1694.), vec2(6090., 1751.), vec2(4930., 1252.)] {
            assert!(
                land.points
                    .iter()
                    .any(|&v| (Vec3::from(v).xz() * METRES - point * sign).length() < 25.),
                "missing graded verge at {}",
                point * sign
            );
        }
    }
}

// Broken lines of planted ground between the mill housing and the road.
const MILL_BEDS: [(Vec2, Vec2, i32); 6] = [
    (vec2(6060., 1795.), vec2(5990., 1804.), 5),
    (vec2(5981., 1808.), vec2(5890., 1818.), 6),
    (vec2(6088., 1725.), vec2(6023., 1727.), 4),
    (vec2(6014., 1728.), vec2(5943., 1740.), 5),
    (vec2(6171., 1716.), vec2(6242., 1711.), 5),
    (vec2(6258., 1710.), vec2(6318., 1701.), 4),
];

// The red cut on the east side of the old works has loose orange spoil.
// Use the actual highways through town so the shoulders follow deviations
// around the surviving houses and vanish beneath the junctions.
fn iron_verges(art: &mut Inlay<'_>) {
    let board = art.board;
    for &road in &board.map.roads {
        let [a, b] = road.map(|p| Vec2::from(p) * (METRES / board.scale));
        let count = (a.distance(b) / 24.).ceil() as i32;
        let along = (b - a).normalize();
        for i in 0..count {
            let at = |i| a.lerp(b, i as f32 / count as f32);
            let (p, q) = (at(i), at(i + 1));
            let mid = p.midpoint(q);
            if (mid.abs() - vec2(5450., 1610.))
                .abs()
                .cmpgt(vec2(1280., 850.))
                .any()
            {
                continue;
            }
            for sign in [-1., 1.] {
                let out = along.perp() * sign;
                let edge = |v: Vec2| {
                    let key = pattern((v + out * 17.).as_ivec2());
                    let width = 19. + 12. * byte(key, 2);
                    [v + out * 10., v + out * 14., v + out * width]
                };
                let ([l, m, n], [r, s, t]) = (edge(p), edge(q));
                let key = pattern((mid + out * 12.).as_ivec2());
                let gravel = mix(0x665248, 0xa17453, byte(key, 2));
                art.quad([l, r, s, m], 0.116, gravel);
                grade(art, [m, s, t, n], [Some(gravel), None], 0.116);
                // The old gutter breaks into silt fans between gratings.
                // Keep the stones loose rather than drawing another lane.
                let u = m.lerp(n, 0.28);
                let v = s.lerp(t, 0.33);
                if key % 5 < 2 {
                    let drain = u.lerp(v, 0.4);
                    art.strip(
                        drain - along * 3.,
                        drain + along * 3.,
                        1.28,
                        0.145,
                        0x594c42,
                    );
                    for j in -3..=3 {
                        let p = drain + along * (j as f32 * 0.79);
                        art.strip(p - out * 0.7, p + out * 0.7, 0.21, 0.154, 0x94816b);
                    }
                }
                for j in 0..6 {
                    let chip = pattern(ivec2(key as i32, j));
                    let p = u.lerp(v, byte(chip, 0)) + out * (byte(chip, 1) * 4. - 1.9);
                    art.strip(
                        p,
                        p + along * (0.6 + 1.3 * byte(chip, 2)),
                        0.47,
                        0.143,
                        tint(gravel, 0.72 + 0.55 * byte(chip, 3)),
                    );
                }
            }
        }
    }
    // A worn foot crossing from the mill houses to the northern
    // pavement. The curved drainage apron stops below the highway.
    for sign in [-1., 1.] {
        for (a, b, _) in MILL_BEDS {
            seam(art, a * sign, b * sign, 20., 0x666437, 0.139);
        }
        art.strip(
            vec2(6081., 1796.) * sign,
            vec2(6067., 1796.) * sign,
            3.5,
            0.184,
            0x957a5b,
        );
        art.rect(vec2(6068., 1795.) * sign, vec2(11., 7.), 0.194, 0x978672);
        let trail = [
            vec2(6095., 1827.),
            vec2(6095., 1820.),
            vec2(6084., 1808.),
            vec2(6080., 1800.),
            vec2(6081., 1792.),
            vec2(6088., 1782.),
            vec2(6090., 1766.),
            vec2(6094., 1750.),
            vec2(6095., 1722.),
            vec2(6104., 1715.),
            vec2(6134., 1716.),
            vec2(6150., 1711.),
            vec2(6157., 1707.),
            vec2(6159., 1702.),
            vec2(6159., 1696.),
        ]
        .map(|p| p * sign);
        for (i, &[a, b]) in trail.array_windows().enumerate() {
            let [u, v] = [i, i + 1].map(|j| normal(&trail, j));
            for side in [-1., 1.] {
                let edge = |p: Vec2, dir: Vec2, d: f32| p + dir * (side * d);
                let strip = |d, e| [edge(a, u, d), edge(b, v, d), edge(b, v, e), edge(a, u, e)];
                grade(art, strip(1.7, 5.1), [Some(0x957a5b), None], 0.181);
                art.quad(strip(0., 1.7), 0.185, 0x957a5b);
                art.quad(strip(0.84, 1.44), 0.198, 0xac9173);
            }
        }
        for (u, v) in [
            (vec2(6071., 1772.), vec2(6091., 1768.)),
            (vec2(6091., 1768.), vec2(6170., 1755.)),
        ] {
            let gutter = (v - u).normalize().perp();
            art.strip(u * sign, v * sign, 3., 0.155, 0x594c42);
            for s in [-1., 1.] {
                art.strip(
                    (u + gutter * (s * 1.6)) * sign,
                    (v + gutter * (s * 1.6)) * sign,
                    0.46,
                    0.16,
                    0xb69b7a,
                );
            }
            for i in 0..7 {
                let p = (u.lerp(v, 0.56) + (v - u).normalize() * (i as f32 * 0.48)) * sign;
                art.strip(p - gutter * 1.4, p + gutter * 1.4, 0.25, 0.168, 0x9b8778);
            }
        }
    }
    for sign in [-1., 1.] {
        let at = |x, z| vec2(x, z) * sign;
        for (x, z, dx, dz) in [(5620., 1708., -137., -59.), (5490., 1778., -158., -125.)] {
            let shelf = [
                at(x, z),
                at(x + dx * 0.23, z + dz * 0.31),
                at(x + dx * 0.51, z + dz * 0.48),
                at(x + dx * 0.79, z + dz * 0.83),
                at(x + dx, z + dz),
            ];
            ledge(art, &shelf, 23., [CINDER, 0xc89467, OXIDE], 0.089);
        }
    }
}

type HaulRoute = [(f32, f32); 7];
const HAUL_LOOPS: [(u32, HaulRoute); 2] = [
    (
        OXIDE,
        [
            (-5583., -1787.),
            (-5560., -1744.),
            (-5507., -1665.),
            (-5460., -1634.),
            (-5416., -1629.),
            (-5395., -1641.),
            (-5392., -1662.),
        ],
    ),
    (
        CINDER,
        [
            (-5849., 3494.),
            (-5825., 3457.),
            (-5802., 3447.),
            (-5754., 3444.),
            (-5727., 3453.),
            (-5712., 3473.),
            (-5702., 3509.),
        ],
    ),
];

impl Board {
    pub(in crate::terrain) fn on_haul_track(&self, p: Vec2, radius: f32) -> bool {
        HAUL_LOOPS.iter().any(|(_, route)| {
            let centre = vec2(route[3].0, route[3].1);
            if p.distance_squared(centre) > (240. + radius).powi(2) {
                return false;
            }
            route.array_windows().any(|&[(a, b), (c, d)]| {
                roads::project(p, vec2(a, b), vec2(c, d)).distance_squared(p)
                    < (8. + radius).powi(2)
            })
        })
    }
}

// The haul loops serve different spoil banks at the road junction and at
// the pumps. The old tyre tracks narrow as they cross the loosened ore.
fn slag_tip_tracks(art: &mut Inlay<'_>) {
    for (axis, route) in HAUL_LOOPS {
        let path = route.map(|(x, z)| vec2(x, z));
        seam(art, path[1], path[5], 64., axis, 0.091);
        worn_loop(art, &path, mix(axis, 0xac855e, 0.72));
        let side = if axis == OXIDE { 1. } else { -1. };
        for i in 0..3 {
            let d = vec2(8. * i as f32, side * (13. + i as f32 * 6.));
            let tip = [
                path[2] + d,
                path[2].midpoint(path[3]) + d + vec2(1., -1.8),
                path[3] + d,
                path[4] + d,
            ];
            ledge(
                art,
                &tip,
                7.5,
                [CINDER, LIME, axis],
                0.104 + i as f32 * 0.004,
            );
        }
    }
    // Broken concrete foundations in the refinery and the old haul cut
    // above North Pit give the industrial sites distinct silhouettes.
    for (p, r) in [
        (vec2(1090., -175.), 89.),
        (vec2(1337., -214.), 71.),
        (vec2(1570., -153.), 58.),
    ] {
        ring(art, p, 0., r, 0.089, 0x504845);
        ring(art, p, r - 17., r, 0.099, 0xb8a57f);
        ring(art, p, r - 28., r - 21., 0.109, 0x73695e);
        art.strip(p, p + Vec2::Y * r, 6., 0.116, 0x897867);
    }
    let ridge = [
        (-284., -6550.),
        (-398., -6680.),
        (-369., -6784.),
        (-105., -6892.),
        (242., -6884.),
        (431., -6763.),
        (498., -6591.),
        (411., -6470.),
    ]
    .map(|(x, z)| vec2(x, z));
    ledge(art, &ridge, 84., [0x36292a, 0xd29658, 0x6e3e29], 0.066);
    haul_track(art, &ridge, 16., 0.071, 0xb67a48);
    ruts(art, &ridge, 0x624331);
}

#[test]
fn red_hill_cross_town_footpath_reaches_both_ends() {
    let board = Board::new(2);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for side in [-1., 1.] {
        for corner in [
            vec2(6090., 1766.),
            vec2(6080., 1796.),
            vec2(6095., 1827.),
            vec2(6159., 1696.),
        ] {
            assert!(
                land.points.iter().any(|&v| {
                    let p = Vec3::from(v);
                    (p.xz() * METRES - corner * side).length() < 8.
                        && (p.y - board.surface(p.xz())) * board.scale > 0.18
                }),
                "missing crossing path at {corner:?}"
            );
        }
    }
}

#[test]
fn basin_column_has_a_graded_shoulder_and_low_verge_markers() {
    let board = Board::new(2);
    let site = vec2(-5790., 3483.);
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

// Broad wheels ride out over packed gravel at the ore turnoffs and
// country junctions. Leave the surveyed asphalt and its paint visible.
pub(super) fn wheel_verge(art: &mut Inlay<'_>, centre: Vec2, u: Vec2, half: f32, ink: u32) {
    for s in [-1., 1.] {
        let section = |i: i32| {
            let p = centre + u * (i as f32 * 10.);
            let grain = byte(pattern(p.round().as_ivec2()), 1);
            let reach = blend((14 - i.abs()) as f32 / 6.);
            let w = if half > 7. { 2.9 } else { 4.8 };
            let rut = half + reach * (1.25 + 0.37 * grain);
            [
                half - 0.16,
                rut - 0.44 * reach,
                rut,
                rut + 0.44 * reach,
                half + reach * (w + grain),
                half + reach * (w + 3. + 2.1 * grain),
            ]
            .map(|d| p + u.perp() * s * d)
        };
        let inks = [
            Some(tint(ink, 0.72)),
            Some(ink),
            Some(tint(ink, 0.56)),
            Some(ink),
            Some(tint(ink, 1.07)),
            None,
        ];
        for i in -14..14 {
            let (a, b) = (section(i), section(i + 1));
            for k in 0..5 {
                grade(
                    art,
                    [a[k], b[k], b[k + 1], a[k + 1]],
                    [inks[k], inks[k + 1]],
                    if half > 7. { 0.181 } else { 0.174 },
                );
            }
        }
    }
}

fn pump_road() -> (Vec2, Vec2) {
    let a = vec2(-7210., 3360.);
    let b = vec2(-5080., 3568.254);
    (
        roads::project(vec2(-5790., 3483.), a, b),
        (b - a).normalize(),
    )
}

// Rusted crash rails and painted end posts on the downhill verge.
// The upstream side stays clear for both entrances to the haul loop.
fn pump_rails(board: &Board, land: &mut Batch) {
    let (p, u) = pump_road();
    let at = |x: f32, h: f32| {
        let q = p + u * x + u.perp() * 13.6;
        point(q, board.surface(q / METRES) * METRES + h)
    };
    for (a, b) in [(-61., -34.), (23., 65.)] {
        for i in 0..=6 {
            let t = a + (b - a) * i as f32 / 6.;
            land.block(
                at(t, 0.69) / METRES,
                vec3(0.51, 1.75, 0.52) / METRES,
                CINDER,
            );
            if i == 0 || i == 6 {
                land.block(
                    at(t, 1.71) / METRES,
                    vec3(0.67, 0.61, 0.71) / METRES,
                    0xffb54b,
                );
            }
            if i > 0 {
                industry::beam(
                    land,
                    at(t - (b - a) / 6., 1.2),
                    at(t, 1.2),
                    0.38,
                    0.68,
                    0xb49674,
                );
            }
        }
    }
}
