//! Salt, ploughed snow and worn approaches around the Sound.
use super::*;

const GRIT: u32 = 0x62636a;
const SALT: u32 = 0xabb5b6;
const OCHRE: u32 = 0xd3a35d;
const SHALE: u32 = 0x59606a;
const TIMBER: u32 = 0x786053;
const GATES: [f32; 3] = [-5200., 0., 4600.];

// Salt and packed snow have the same lighting and grain as the ground.
// Applying the concrete finish here would frost the entire shoulder white.
fn drift(art: &mut Inlay<'_>, corners: [Vec2; 4], lift: f32, paint: impl Fn(Vec2) -> u32) {
    let board = art.board;
    board.drape_surface(corners.map(|v| v / METRES), lift, |tri| {
        if tri
            .iter()
            .any(|v| v.xz().abs().max_element() > 50. || board.shore(v.xz()) <= 0.08)
        {
            return;
        }
        let normals = tri.map(|v| {
            let g = board.gradient(v.xz());
            vec3(-g.x, 1., -g.y).normalize()
        });
        art.land
            .shaded_tri(tri, tri.map(|v| paint(v.xz() * METRES)), normals);
    });
}

// Feather each shoulder into the terrain. A dark wet lip catches the grit
// closest to the road. Wind thickens the pale bank on the leeward side.
fn verge(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, colour: u32) {
    let count = (a.distance(b) / 59.).ceil() as u32;
    let across = (b - a).normalize().perp();
    let start = art.land.points.len();
    let board = art.board;
    for side in [-1., 1.] {
        let offset = across * side;
        let section = |i: u32| {
            let t = i as f32 / count as f32;
            let p = a.lerp(b, t);
            let snow = grain::pigment(p / 3800. + side * 0.13, 32, 32);
            let depth = width * (0.41 + 0.47 * snow + 0.07 * side);
            let span = 5. + depth * blend(t.min(1. - t) * 9.);
            [p, p + offset * span]
        };
        for i in 0..count {
            let [l, m] = section(i);
            let [x, y] = section(i + 1);
            let d = x - l;
            drift(art, [l, m, y, x], 0.062, |p| {
                let t = ((p - l).dot(d) / d.length_squared()).clamp(0., 1.);
                let radius = (m - l).lerp(y - x, t).length();
                let f = (p - l).dot(offset) / radius;
                let wet = grain::pigment(p / 5950., 64, 64);
                let snow = blend(f * 1.42 + wet + 0.11 * side);
                let ink = mix(colour, SALT, 0.78 * snow);
                let q = p / METRES;
                let shade = board.hillshade(q, board.surface(q), ink);
                mix(
                    board.rim_colour(q),
                    shade,
                    (1. - blend((f - 0.38) / 0.62)) * 0.89,
                )
            });
        }
    }
    art.land.pasture(start);
}

// A plough pulls off the road in a long arc, leaving a damp track in the
// swept surface and a low bank of churned snow at the far edge.
fn turnout(art: &mut Inlay<'_>, a: Vec2, b: Vec2, depth: f32, paint: u32) {
    let axis = (b - a).normalize();
    let n = axis.perp();
    let board = art.board;
    let count = (a.distance(b) / 19.).ceil().max(10.) as u32;
    let section = |i: u32| {
        let t = i as f32 / count as f32;
        let p = a.lerp(b, t);
        let sweep = blend(t * 4.3) * blend((1. - t) * 3.65);
        let far = depth * sweep;
        let drift = 0.24 + 0.19 * grain::pigment(p / 2870., 64, 64);
        [p, p + n * far, p + n * far * (1. + drift)]
    };
    let start = art.land.points.len();
    for i in 0..count {
        let [l, m, r] = section(i);
        let [x, y, z] = section(i + 1);
        let at = |p: Vec2| ((p - l).dot(axis) / (x - l).length()).clamp(0., 1.);
        drift(art, [l, m, y, x], 0.085, |p| {
            let edge = (m - l).lerp(y - x, at(p)).length();
            let wet = (p - l).dot(n) / edge.max(0.1);
            let scuff = grain::pigment(p / 2010., 64, 64);
            let ash = tint(paint, 0.93 + scuff * 0.26 - 0.12 * wet);
            mix(ash, SALT, 0.39 * blend(5. * (wet - 0.81) + scuff))
        });
        drift(art, [m, r, z, y], 0.085, |p| {
            let edge = (r - m).lerp(z - y, at(p)).length();
            let f = (p - m.lerp(y, at(p))).dot(n) / edge.max(0.1);
            let slush = mix(SALT, paint, 0.24 + 0.46 * grain::pigment(p / 3600., 64, 64));
            mix(slush, board.rim_colour(p / METRES), blend(f))
        });
    }
    art.land.pasture(start);
    // Follow the curve through both throats and let the road hide the ends.
    for i in 0..count {
        let [l, m, _] = section(i);
        let [x, y, _] = section(i + 1);
        for offset in [-1.75, 1.75] {
            art.strip(
                l.lerp(m, 0.49) + n * offset,
                x.lerp(y, 0.49) + n * offset,
                1.4,
                0.099,
                mix(0x282b33, paint, 0.24),
            );
        }
    }
}

fn pass(art: &mut Inlay<'_>) {
    // Frostgate and the two stations on the sheltered side of the saddle.
    verge(
        art,
        vec2(-1350., -6800.),
        vec2(1400., -6800.),
        58.,
        0x96a1a8,
    );
    turnout(art, vec2(0., -6800.), vec2(0., -7120.), 39., 0x4e5358);
    turnout(art, vec2(-256., -6800.), vec2(-16., -6800.), 25., 0x75868e);
    // The dark Icefalls bend and windward eastern fork.
    for (x, shade) in [(-1., 0x83919a), (1., 0x4d5359)] {
        let fork = vec2(x * 3600., -6800.);
        let slope = vec2(x * 4800., -3600.);
        let ramp = vec2(x * 6400., -4600.);
        verge(art, fork, slope, 52., shade);
        turnout(art, fork, fork.lerp(slope, 0.09), 31., shade);
        turnout(art, ramp, ramp.lerp(fork, 0.08), 36., shade);
        let gate = vec2(x * 9600., -5200.);
        verge(art, ramp, gate, 42., shade);
        let coast = vec2(x * 5600., 5200.);
        verge(
            art,
            coast,
            vec2(x * 9600., 4600.),
            48.,
            if x < 0. { GRIT } else { SALT },
        );
        turnout(
            art,
            coast,
            coast.lerp(vec2(x * 6600., 1000.), 0.067),
            29.,
            shade,
        );
    }
    verge(art, vec2(-4800., -3600.), vec2(-4200., -2900.), 69., GRIT);
}

// The northern terminals have a queue in the west and signal paint on
// Beacon Rock's side. Freight traffic uses the larger southern bridgeheads.
fn terminals(art: &mut Inlay<'_>) {
    let ferry = vec2(-2400., -800.);
    let beacon = vec2(2400., -800.);
    let west = vec2(-3000., 3600.);
    let east = vec2(3000., 3600.);
    for (p, spacing, ink) in [
        (ferry, 825., SALT),
        (beacon, 885., GRIT),
        (west, 910., TIMBER),
        (east, 725., SHALE),
    ] {
        let end = p - Vec2::X * spacing * p.x.signum();
        verge(art, p, end, 46., ink);
    }

    // The rail line crosses the road 180 m from Ferry. The queue opens
    // beyond the rails and leaves room to merge before the abutment.
    let queue = ferry + vec2(214., 0.);
    turnout(art, queue, queue + vec2(332., 0.), 47., 0x494c53);
    for row in 0..3 {
        let y = 12. + row as f32 * 9.;
        let head = queue + vec2(226. - 4. * row as f32, y);
        let back = head - Vec2::X * (137. - 9. * row as f32);
        art.strip(back, head, 1.05, 0.115, 0x969b96);
        art.strip(head, head + vec2(0., 8.), 2.3, 0.129, OCHRE);
        for dy in [3., 6.] {
            let line = Vec2::Y * dy;
            art.strip(back + line, head + line, 1.28, 0.112, 0x35383c);
        }
    }
    art.strip(
        queue + vec2(86., 39.),
        queue + vec2(222., 39.),
        1.45,
        0.12,
        SALT,
    );

    // A short signal refuge faces the opposite direction at Beacon.
    let landing = beacon - vec2(215., 0.);
    turnout(art, landing, landing - vec2(238., 0.), 36., 0x414c52);
    for i in 0..6 {
        let mark = landing - vec2(64. + i as f32 * 16., 11.);
        art.strip(
            mark,
            mark + vec2(-11., -17.),
            2.7,
            0.116,
            if i % 3 == 0 { SALT } else { OCHRE },
        );
    }
    verge(art, vec2(1800., -840.), vec2(1800., -1350.), 24., 0x6c757a);
    turnout(art, vec2(1800., -840.), vec2(1800., -1020.), 23., 0x46515d);

    // The west yard has a wide timber bunk and a smaller overflow bay.
    // Stagger the ends of the paired skids, with wet bark between them.
    let bunk = west + vec2(82., 0.);
    turnout(art, bunk, bunk + vec2(323., 0.), 62., 0x775e4d);
    turnout(
        art,
        bunk + vec2(536., 0.),
        bunk + vec2(333., 0.),
        33.,
        0x64584c,
    );
    for (start, end, y, angle) in [
        (87., 223., 14., 3.),
        (104., 238., 32., -4.),
        (73., 221., 44., 2.),
    ] {
        let a = bunk + vec2(start, y);
        let b = bunk + vec2(end, y + angle);
        art.strip(a, b, 10., 0.105, 0x645044);
        for side in [-1., 1.] {
            let dy = Vec2::Y * 3.4 * side;
            art.strip(a + dy, b + dy, 1.9, 0.116, 0x3c3938);
        }
        for t in [0.09, 0.88] {
            let p = a.lerp(b, t);
            art.strip(p - Vec2::Y * 5., p + Vec2::Y * 5., 3.2, 0.122, 0xa58360);
        }
    }

    // The east crane's steel rails bracket a series of rust-stained bays.
    let gantry = east - vec2(46., 0.);
    turnout(art, gantry, gantry - vec2(359., 0.), 65., 0x505860);
    for h in [15., 54.] {
        let start = gantry - vec2(83., h);
        let end = gantry - vec2(262., h);
        art.strip(start, end, 6., 0.11, 0x985c42);
        art.strip(start, end, 2.3, 0.126, 0x343842);
    }
    for i in 0..5 {
        let p = gantry - vec2(98. + i as f32 * 32., 21.);
        if i == 1 || i == 3 {
            art.rect(p - vec2(15., 13.), vec2(25., 22.), 0.108, 0x74584a);
        }
        art.strip(p, p - vec2(0., 26.), 1.4, 0.114, OCHRE);
        art.strip(p, p - vec2(9., 0.), 1.4, 0.127, OCHRE);
    }
}

fn sidings(art: &mut Inlay<'_>) {
    let scale = METRES / art.board.scale;
    for stop in &art.board.map.railway().stops {
        let district = &art.board.map.buildings[stop.id];
        let ink = match district.name {
            "Timberhook" | "Sawbridge" => TIMBER,
            "Stormforge" => 0x393b44,
            "Spruce Mill" => 0x535660,
            "Winter Rye" | "North Acre" => 0x818c97,
            _ => continue,
        };
        let p = stop.at * scale;
        let town = Vec2::from(district.pos) * scale;
        let to = p.lerp(town, 0.81);
        verge(art, p, to, 86., ink);
        art.rect(p, vec2(290., 108.), 0.074, tint(ink, 0.83));
        turnout(art, p, to, 29., ink);
    }
    verge(art, vec2(6700., 966.), vec2(8690., 304.), 62., 0x8b989e);
    verge(art, vec2(-6720., 960.), vec2(-8280., 440.), 36., GRIT);
    // Approach to Tar Wharf runs across the narrow shingle south of the tanks.
    let wharf = vec2(-4600., 6550.);
    let beach = vec2(-4350., 6880.);
    verge(art, wharf, beach, 39., SHALE);
    art.strip(wharf, beach, 9., 0.087, 0x4f4b4b);
    turnout(art, wharf.lerp(beach, 0.41), beach, 24., TIMBER);
}

pub(super) fn draw(art: &mut Inlay<'_>) {
    pass(art);
    terminals(art);
    sidings(art);
}

// Leave the ploughed ground clear of purely decorative crops and rail fences.
// Working farms, garrison footprints and movement costs are independent.
pub(super) fn prepared(p: Vec2) -> bool {
    let x = p.x.abs();
    let north = (p.y + 800.).abs() < 215. && (1660.0..2490.0).contains(&x);
    let south = (p.y - 3600.).abs() < 244. && (2240.0..3140.0).contains(&x);
    let gate = x > 9560. && GATES.into_iter().any(|y| (p.y - y).abs() < 250.);
    north || south || gate || (x > 3400. && p.y > 6900.) || p.y < -8200.
}

pub(super) fn heath(p: Vec2, colour: u32) -> u32 {
    if p.y < 6500. {
        return colour;
    }
    let drift = grain::pigment(p / 15000., 32, 128);
    let wash = blend((p.y - 6560.) / 1150. + drift * 0.43);
    let paint = mix(0x59645f, 0xabb8c1, blend(drift * 1.8 + 0.4));
    mix(colour, paint, 0.68 * wash)
}

// Glacial deposits follow the contours and the water survey. Painting them
// into the ground keeps their edges continuous on steep faces and fine banks.
pub(super) fn mineral(p: Vec2, shore: f32, height: f32, colour: u32) -> u32 {
    let mut ground = heath(p, colour);
    let wind = grain::pigment(vec2(0.8, 0.6).rotate(p) / 21500., 16, 64);
    let seam = grain::pigment(p / 17200., 64, 32);
    if p.x.abs() > 9000. {
        // Ploughed salt on the high road, soot and bark at the freight
        // gate, washed shingle under the lower depot. Blend through the
        // entrances to leave the shed platforms and road markings clear.
        let freight = if p.x > 0. { 0x343c49 } else { 0x564941 };
        let coastal = if p.x > 0. { 0x73655a } else { 0x576863 };
        for (z, ink) in GATES.into_iter().zip([0x667789, freight, coastal]) {
            let inner = blend((p.x.abs() - 9000.) / 640.);
            let snow = blend(((p.y - z).abs() - 176.) / 250. + 0.54 * wind);
            let worn = tint(ink, 0.90 + 0.35 * seam);
            ground = mix(ground, worn, 0.77 * inner * (1. - snow));
        }
    }
    let crest = blend((height + 134. * wind - 400.) / 360.);
    if crest > 0. {
        // Strata tilt eastward through the two high saddles. Discontinuous
        // bands of exposed rock give way to wind-packed snow in the gullies.
        let strata = height + 0.088 * p.x + 207. * seam + 93. * wind;
        let ledge = blend((strata / 56.).sin() + 0.78 * wind - 0.12);
        let slate = mix(0x3d4857, 0x787f83, blend(0.52 + 1.34 * seam));
        let face = mix(0xc6d2d8, slate, ledge);
        ground = mix(ground, face, crest * (0.19 + 0.27 * ledge));
    }
    // The branching snow chute narrows behind Frostgate. Its two flanks
    // collect different amounts of snow under the prevailing wind.
    if p.y < -7610. && p.x.abs() < 1500. {
        let rise = (-p.y - 7610.) / 2260.;
        let x = p.x + 290. * wind + 137. * seam;
        let fork = (x + 120. * rise).abs() - 690. * rise;
        let chute = blend(1. - fork.abs() / (178. + 192. * rise));
        let load = blend(rise * 4.) * blend((1. - rise) * 4.);
        ground = mix(ground, 0xc0cdd2, chute * load * (0.52 + 0.58 * wind));
    }
    if (0. ..320.).contains(&shore) {
        let reach = blend(1. - shore / 248. + wind * 0.67 + seam * 0.54);
        let drift = grain::pigment(p / 11500., 128, 128);
        let timber = blend((-p.x - 2950.) / 1470.);
        let shale = mix(SHALE, 0x776755, timber);
        let beach = mix(shale, 0x98a7ab, blend(0.43 + 1.22 * drift + wind));
        ground = mix(ground, beach, 0.68 * reach);
    }
    ground
}

#[test]
fn the_three_supply_routes_have_distinct_ground_under_the_sheds() {
    let base = 0x829299;
    for side in [-1., 1.] {
        let stains =
            [-5200., 0., 4600.].map(|y| mineral(vec2(side * 9800., y + 100.), 1200., 100., base));
        assert!(!stains.contains(&base));
        assert_ne!(stains[0], stains[1]);
        assert_ne!(stains[1], stains[2]);
        assert_ne!(stains[2], stains[0]);
    }
}

#[test]
fn keep_traffic_yards_clear_of_fields_and_off_the_crossings() {
    let board = Board::new(3);
    let mut land = Batch::default();
    terminals(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let to_metres = METRES / board.scale;
    for &[x, _, z] in &land.points {
        let p = vec2(x, z);
        assert!(
            board.shore(p) * METRES >= 105.,
            "on approach toe {}",
            p * METRES
        );
        let q = p * METRES;
        let width = if q.y < 0. {
            (q.y + 800.).abs()
        } else {
            (q.y - 3600.).abs()
        };
        if (q.x - 1800.).abs() > 40. {
            assert!(width < 88., "oversize turnout at {q}");
        }
    }
    for &entry in board.map.entries.iter().flatten() {
        let p = Vec2::from(entry) * to_metres;
        for side in [-1., 1.] {
            assert!(
                prepared(p + vec2(p.x.signum() * 280., side * 190.)),
                "crops at gate {p}"
            );
        }
    }
}

#[test]
fn frostgate_gull_fold_and_sound_dam_have_no_detached_paving() {
    let board = Board::new(3);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for (place, centre, radius) in [
        ("Frostgate chute", vec2(-300., -8660.), 360.),
        ("Gull Fold pasture", vec2(6490., 5650.), 95.),
        ("Sound Dam shore", vec2(5080., 1240.), 172.),
    ] {
        assert!(
            land.points
                .iter()
                .all(|&[x, _, z]| (vec2(x, z) * METRES).distance(centre) > radius),
            "detached paving in {place}"
        );
    }
}

#[test]
fn every_bleak_sound_objective_has_a_dressed_approach() {
    let board = Board::new(3);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for site in board.map.zones.iter() {
        let centre = Vec2::from(site.pos) * METRES / board.scale;
        let close = land
            .points
            .iter()
            .filter(|&&[x, _, z]| (vec2(x, z) * METRES).distance(centre) < 130.)
            .count();
        assert!(close > 6, "undressed approach at {}", site.name);
    }
}
