//! The Crown's mountain roads, signal terraces and ruined palace gardens.
use super::*;
mod gates;
pub(super) use gates::draw as gates;
use std::f32::consts::TAU;
use woods::{byte, pattern};

const ASHLAR: u32 = 0xa18f75;
const GRAVEL: u32 = 0xbeb198;
const BASALT: u32 = 0x5f5c59;
const BEACON: Vec2 = vec2(-1200., -1000.);
const CITADEL: Vec2 = vec2(1200., 1000.);
const WEST: Vec2 = vec2(-3600., 0.);
const CALVARY: Vec2 = vec2(0., -4200.);
const MILL: Vec2 = vec2(-6600., 3400.);
const VIGIL: Vec2 = vec2(-6800., -5800.);
const WATCH: Vec2 = vec2(-3400., 6400.);

pub(super) fn draw(art: &mut Inlay<'_>) {
    ring(art);
    beacon(art);
    citadel(art);
    loading_bays(art);
    waterworks(art);
}

// Keep incidental plots clear of the turns, the remains on the ridge
// and the first stretch of the six dispatch roads.
pub(super) fn prepared(p: Vec2) -> bool {
    let q = p.abs();
    gates::reserved(p)
        || (p.x > 1080. && p.x < 1470. && (225. ..1050.).contains(&p.y))
        || (q.x > 9380. && (q.y - 7200.).abs().min(q.y) < 230.)
        || [
            vec2(-3520., 6540.),
            vec2(-6740., 3320.),
            vec2(-6780., -5980.),
            vec2(6660., 5940.),
            vec2(3520., -6540.),
            vec2(6740., -3320.),
        ]
        .into_iter()
        .any(|c| p.distance_squared(c) < 130. * 130.)
        || p.distance_squared(BEACON) < 190. * 190.
        || [VIGIL, MILL, WEST, CALVARY, WATCH, CITADEL]
            .into_iter()
            .any(|c| p.distance_squared(c).min(p.distance_squared(-c)) < 119. * 119.)
}

// Give the reserves their own understorey over a broad patch of slope.
// Vary the boundary with the same drift as the surrounding canopy.
pub(super) fn heath(p: Vec2, colour: u32) -> u32 {
    let drift = grain::pigment(p / 19000., 64, 32);
    let stand = grain::pigment(p / 13300., 16, 64);
    let cool = mix(0x384e3e, 0x655739, blend(0.5 + p.y * 0.000055 + drift));
    let mut shade = mix(colour, cool, 0.16 + 0.31 * blend(0.5 + stand * 1.7));
    for (site, radius, ink) in [
        (vec2(-7200., -8400.), 1340., 0x84733f), // Stag Fell
        (vec2(3600., 3200.), 1430., 0x355749),   // Kingswood
        (vec2(-6800., 7600.), 1550., 0x3e5036),  // Crownfall
        (vec2(-2800., 4600.), 730., 0x315047),   // Watch Dam
    ] {
        let patch = blend(1.55 - p.distance(site) * (1.68 / radius) + 0.46 * drift);
        shade = mix(shade, ink, patch * (0.52 + 0.31 * stand));
    }
    let q = if p.x < 0. { -p } else { p };
    for c in [vec2(5000., 1200.), vec2(3800., -7200.)] {
        let litter = blend((700. - q.distance(c)) / 340. + drift * 0.6);
        shade = mix(shade, 0x796247, litter * 0.46);
    }
    shade
}

pub(super) fn mineral(p: Vec2, shore: f32, height: f32, colour: u32) -> u32 {
    let drift = grain::pigment(p / 14800., 32, 64);
    let run = grain::pigment(vec2(0.8, 0.6).rotate(p) / 16400., 32, 8);
    let rise = height + run * 105. + drift * 60.;
    // Replace the regular altitude stripes above the abbeys with offset
    // beds. The dark, sheltered gullies cut through both rock colours.
    let strata = grain::pigment(vec2(p.x - p.y, rise * 5.) / 19500., 16, 32);
    let gully = blend(1. - (run + 0.41 * drift).abs() * 5.);
    let slate = mix(0x68655e, 0xb5a288, blend(0.53 + strata * 1.7 + drift * 0.4));
    let rock = mix(slate, 0x5b594a, 0.56 * gully);
    let exposure = blend((rise - 315.) / 460.);
    let mut ground = mix(colour, rock, exposure * (0.56 + 0.37 * drift));
    if (0. ..310.).contains(&shore) {
        let wash = blend(1. - shore / 310. + drift * 0.5);
        let grass = mix(0x526146, 0x958669, blend(run * 2. + drift + 0.42));
        ground = mix(ground, grass, wash * 0.56);
        let watch = blend((550. - p.distance(vec2(-2800., 4600.))) / 180.);
        ground = mix(ground, 0x3e5440, watch * wash * 0.7);
    }
    // Downhill runnels on the Royal Guard slope.
    let wash = blend(1. - p.distance(vec2(7370., 4360.)) / 1180.);
    let runnel = blend(1. - (drift + 0.31 * run).abs() * 5.);
    ground = mix(ground, 0x615c43, wash * runnel * 0.61);

    // The drying meadows around the grain villages give way to cooler
    // pasture at the dairies. Carry these colours out into the field gaps.
    let q = if p.x > 0. { -p } else { p };
    let west = p.x < 0.;
    for (site, ink) in [
        (vec2(-5600., 3400.), if west { 0x9a784b } else { 0x797845 }),
        (vec2(-2400., 200.), if west { 0xa78753 } else { 0x907144 }),
        (vec2(-7200., 2800.), if west { 0x62734c } else { 0x636541 }),
        (vec2(-5600., -6800.), if west { 0x515e3d } else { 0xa48752 }),
    ] {
        let meadow = blend((710. - q.distance(site)) / 495. + run * 0.39);
        ground = mix(ground, ink, meadow * (0.53 + 0.28 * drift));
    }
    if p.x * p.y < 0. {
        let crop = if west { 0x707847 } else { 0xad955b };
        let field = blend((p.x.abs() - 7300.) / 1280.) * blend((p.y.abs() - 5600.) / 1570.);
        ground = mix(ground, crop, field * (0.25 + 0.31 * blend(0.5 + run * 2.)));
    }
    // Pale limestone rubble brightens streets between the two exchanges.
    // The darker belt of the old city wall falls off into market gardens.
    let radius = (p / vec2(1730., 1600.)).length() + 0.1 * drift;
    let inner = blend((1.03 - radius) * 4.);
    let belt = blend((1.29 - radius) * 3.6);
    let stone = mix(0x535d53, 0xc1ac91, inner);
    let city = mix(ground, stone, belt * (0.65 + 0.23 * run));
    // Continuous lawns link the forecourts across the rail cutting. Leave
    // a limestone margin uphill where the suburbs return to open fields.
    let common = (p / vec2(1290., 1030.)).length();
    let grass = mix(0x53613f, 0x82834c, blend(0.54 + run + 0.43 * drift));
    mix(
        city,
        grass,
        0.82 * blend((1.18 - common) * 2.6 + drift * 0.3),
    )
}

// A narrow skirt of wheel-worn soil beside the carriageway. The outer
// vertices take their actual ground colour and normal. Only paint dry
// cells and keep the soil finish out from under the stone at the turns.
fn verge(art: &mut Inlay<'_>, a: Vec2, b: Vec2, ink: u32) {
    let board = art.board;
    let count = (a.distance(b) / 95.).ceil() as usize;
    let along = (b - a).normalize();
    let start = art.land.points.len();
    for side in [-1., 1.] {
        let n = along.perp() * side;
        let section = |i: usize| {
            let t = i as f32 / count as f32;
            let p = a.lerp(b, t);
            let gravel = grain::pigment(p / 6100. + side * 0.35, 32, 32);
            let width = 11. + (9. + 15. * gravel) * blend(t.min(1. - t) * 24.);
            [p + n * 10., p + n * width]
        };
        for i in 0..count {
            let [l, r] = section(i);
            let [m, s] = section(i + 1);
            let span = l.distance(m);
            board.drape_surface([l, r, s, m].map(|p| p / METRES), 0.061, |tri| {
                if tri.iter().any(|v| board.shore(v.xz()) <= 0.08) {
                    return;
                }
                let colours = tri.map(|v| {
                    let p = v.xz();
                    let d = p * METRES - l;
                    let t = (d.dot(along) / span).clamp(0., 1.);
                    let distance = (r - l).lerp(s - m, t).length();
                    let wear = blend(1. - d.dot(n) / distance.max(0.1));
                    let gravel = board.hillshade(p, board.surface(p), ink);
                    mix(board.rim_colour(p), gravel, wear * 0.79)
                });
                let normals = tri.map(|v| {
                    let g = board.gradient(v.xz());
                    vec3(-g.x, 1., -g.y).normalize()
                });
                art.land.shaded_tri(tri, colours, normals);
            });
        }
    }
    art.land.pasture(start);
}

// Build a fillet between neighbouring roads, tucked under the tarmac at
// both ends. Wide turns have a stone gutter and occasional replacement
// slabs. Acute joins disappear under the asphalt without spiky corners.
fn junction(art: &mut Inlay<'_>, centre: Vec2, ink: u32) {
    let board = art.board;
    let mut angles = Vec::new();
    for road in board.map.roads.iter().chain(&board.map.secondary_roads) {
        let [a, b] = road.map(|p| Vec2::from(p) * (METRES / board.scale) - centre);
        let d = b - a;
        if (a + d * (-a.dot(d) / d.length_squared()).clamp(0., 1.)).length_squared() < 1. {
            for p in [a, b] {
                if p.length_squared() > 1. {
                    angles.push(p.to_angle());
                }
            }
        }
    }
    angles.sort_by(f32::total_cmp);
    if let Some(&a) = angles.first() {
        angles.push(a + TAU);
    }
    for &[a, b] in angles.array_windows() {
        let gap = b - a;
        let mid = Vec2::from_angle((a + b) * 0.5);
        let seed = pattern((centre + mid * 64.).as_ivec2());
        let radial = 67. + 24. * byte(seed, 0);
        let start = Vec2::from_angle(a) * radial;
        let end = Vec2::from_angle(b) * radial;
        let control = mid * (18. + 52. * blend((gap - 1.8) / 1.8));
        let at = |t: f32| centre + start.lerp(control, t).lerp(control.lerp(end, t), t);
        let n = (gap * 9.).ceil().max(4.) as usize;
        for i in 0..n {
            let [p, q] = [i, i + 1].map(|j| at(j as f32 / n as f32));
            let [l, r] = [p, q].map(|v| v.lerp(centre, 0.082));
            let tone = byte(pattern(p.as_ivec2()), 1);
            art.quad(
                [l, r, centre, centre],
                0.096,
                mix(ink, BASALT, 0.15 + tone * 0.08),
            );
            art.quad([p, q, r, l], 0.096, mix(ink, BASALT, 0.52));
            if tone > 0.21 {
                art.strip(
                    p.lerp(q, 0.05),
                    p.lerp(q, 0.95),
                    1.45,
                    0.109,
                    mix(ink, GRAVEL, 0.46),
                );
            }
        }
    }
}

fn ring(art: &mut Inlay<'_>) {
    // Ballast through the capital crossing and the two freight districts.
    for path in art.board.map.railway().paths() {
        for &[a, b] in path.array_windows() {
            let [p, q] = [a, b].map(|p| p * (METRES / art.board.scale));
            let mid = p.midpoint(q);
            if mid.abs().max_element() < 670.
                || (mid.x.abs() > 6550. && (mid.y.abs() - 3550.).abs() < 500.)
            {
                art.strip(p, q, 30., 0.127, 0x73655b);
                art.strip(p, q, 21., 0.135, 0x4e494b);
            }
        }
    }
    junction(art, Vec2::ZERO, 0x847665);
    junction(art, BEACON, ASHLAR);
    junction(art, CITADEL, 0x998573);
    for sign in [-1., 1.] {
        let west = sign > 0.;
        for (site, dark, light) in [
            (WEST, 0x786f65, 0xad9f87),
            (CALVARY, 0xb6a88f, 0x916b57),
            (VIGIL, 0x796f63, 0x9f937f),
            (WATCH, 0x9e907d, 0x69625c),
            (MILL, 0x8c7158, 0x73605a),
        ] {
            junction(art, site * sign, if west { dark } else { light });
        }
        let bend = vec2(-6400., -800.) * sign;
        verge(art, vec2(-9600., 0.) * sign, bend, 0x887d65);
        verge(art, bend, WEST * sign, 0x747355);
        verge(art, vec2(-9600., -7200.) * sign, VIGIL * sign, 0x81745e);
        verge(art, vec2(-9600., 7200.) * sign, MILL * sign, 0x7d765a);
        verge(art, vec2(-2000., -7200.) * sign, -WATCH * sign, 0x826f5c);
        for end in [CALVARY, -CALVARY] {
            verge(art, WEST * sign, end, 0x867963);
        }
    }
}

// Surviving arcs of the signal terraces. The lower steps follow the
// inside of the bend. Grass and a few broken courses separate the tiers.
fn beacon(art: &mut Inlay<'_>) {
    let at = |degrees: f32, radius: f32| BEACON + Vec2::from_angle(degrees.to_radians()) * radius;
    for (from, to, radius) in [
        (169., 275., 52.),
        (183., 280., 78.),
        (179., 247., 113.),
        (217., 265., 143.),
        (60., 132., 63.),
        (78., 137., 91.),
    ] {
        let n = ((to - from) * radius * 0.002_f32).ceil() as usize;
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|j| from + (to - from) * j as f32 / n as f32);
            let key = pattern(at(a, radius).as_ivec2());
            if radius > 105. && byte(key, 0) < 0.17 {
                continue;
            }
            let depth = 12. + byte(key, 2) * 2.;
            let strip = |u, v| [at(a, u), at(b, u), at(b, v), at(a, v)];
            art.quad(strip(radius, radius + 3.), 0.091, 0x726455);
            art.quad(
                strip(radius + 3., radius + depth),
                0.091,
                mix(ASHLAR, GRAVEL, byte(key, 1) * 0.62),
            );
            art.quad(strip(radius + 3., radius + 4.5), 0.103, GRAVEL);
        }
    }
    for (angle, end) in [(201., 127.), (237., 157.), (103., 105.)] {
        let p = at(angle, 35.);
        let q = at(angle, end);
        art.strip(p, q, 8., 0.114, 0x877760);
        let along = (q - p).normalize();
        let n = along.perp();
        for j in 1..((end - 35.) / 4.) as usize {
            let t = p + along * (4. * j as f32);
            art.strip(t - n * 3.6, t + n * 3.6, 1.65, 0.124, 0xb5a487);
        }
    }
}

// Stone footings of the old walled gardens. Low courses disappear in
// places, leaving discoloured soil on their original alignment.
fn footing(art: &mut Inlay<'_>, a: Vec2, b: Vec2) {
    let n = (a.distance(b) / 8.).ceil() as usize;
    for i in 0..n {
        let [p, q] = [i, i + 1].map(|j| a.lerp(b, j as f32 / n as f32));
        let key = pattern(p.as_ivec2());
        let stone = byte(key, 1);
        if stone < 0.12 {
            continue;
        }
        art.strip(p, q, 7., 0.089, 0x6d6357);
        if stone > 0.25 {
            let ink = mix(0x827769, 0xbcac91, byte(key, 2));
            art.strip(p.lerp(q, 0.04), p.lerp(q, 0.95), 4.6, 0.101, ink);
        }
    }
}

fn citadel(art: &mut Inlay<'_>) {
    // The mountainside walk runs up to a half-round belvedere below
    // The Ramparts. Keep its radiating steps clear of the settlement.
    let axis = (vec2(1400., 0.) - CITADEL).normalize();
    let n = axis.perp();
    let at = |x: f32, y: f32| CITADEL + n * x + axis * y;
    let stone = 0x9a8670;
    art.strip(at(0., 32.), at(0., 530.), 13., 0.084, stone);
    for sign in [-1., 1.] {
        let x = sign * 6.;
        art.strip(at(x, 49.), at(x, 530.), 1.35, 0.099, 0xb5a58b);
    }
    let fan = |i: usize, r: f32| {
        let t = (i as f32 / 24. - 0.5) * TAU * 0.5;
        at(r * t.sin(), 530. + r * t.cos())
    };
    for i in 0..24 {
        for (inner, outer, ink) in [
            (0., 21., stone),
            (21., 24., BASALT),
            (24., 38., ASHLAR),
            (38., 42., 0x77685a),
            (42., 45., GRAVEL),
        ] {
            art.quad(
                [
                    fan(i, inner),
                    fan(i, outer),
                    fan(i + 1, outer),
                    fan(i + 1, inner),
                ],
                0.107,
                ink,
            );
        }
    }
    // Two sunken gardens ended at different elevations. Cross-walks
    // lead out to the surviving stair, with wall returns on the far side.
    for (sign, outer, bottom, top, count) in [(-1., 103., 115., 341., 2), (1., 80., 95., 530., 3)] {
        let edge = |x, y| at(x * sign, y);
        art.strip(edge(26., bottom), edge(26., top), 6., 0.081, 0x8d806b);
        for bay in 0..=count {
            let h = bottom + (top - bottom) * bay as f32 / count as f32;
            art.strip(edge(0., h), edge(outer - 4., h), 6., 0.086, 0x8d806b);
            for j in 0..6 {
                let x = outer - 12. - j as f32 * 2.;
                art.strip(edge(x, h - 3.), edge(x, h + 3.), 1.1, 0.111, 0xb7a189);
            }
            if bay < count {
                let end = bottom + (top - bottom) * (bay + 1) as f32 / count as f32;
                footing(art, edge(outer, h), edge(outer, end));
                footing(art, edge(outer - 3.5, h + 13.), edge(44., h + 13.));
                footing(art, edge(outer - 3.5, end - 14.), edge(59., end - 14.));
                // A slender, silted rill down the long axis of each bed.
                let x = outer * 0.5 + 12.;
                let p = edge(x, h + 27.);
                let q = edge(x, end - 29.);
                art.strip(p, q, 6., 0.078, 0x827a63);
                art.strip(p + axis * 2., q - axis * 2., 3.5, 0.093, 0x505a4a);
            }
        }
    }
}

// Let the loading surface flare from and return to the road. The worn
// edge follows the wheel path, with short paint marks on the deeper bays.
fn lay_by(art: &mut Inlay<'_>, a: Vec2, b: Vec2, depth: f32, ink: u32) {
    let n = (b - a).normalize().perp();
    let at = |t: f32| {
        let edge = depth * blend(t * 3.8) * blend((1. - t) * 3.);
        a.lerp(b, t) + n * (10. + edge)
    };
    for i in 0..16 {
        let [u, v] = [i, i + 1].map(|j| j as f32 / 16.);
        let [p, q] = [at(u), at(v)];
        let [l, r] = [a.lerp(b, u), a.lerp(b, v)];
        art.quad([l, p, q, r], 0.075, ink);
        art.strip(
            l.lerp(p, 0.86),
            r.lerp(q, 0.86),
            1.45,
            0.089,
            tint(ink, 0.78),
        );
    }
    if depth > 18. {
        for i in 0..5 {
            let p = at(0.32 + i as f32 * 0.075);
            art.strip(p - n * 6., p - n * 13., 0.75, 0.107, 0xb8a170);
        }
    }
}

fn loading_bays(art: &mut Inlay<'_>) {
    for sign in [-1., 1.] {
        let west = sign > 0.;
        for (gate, destination, depth, paint) in [
            (-7200., VIGIL, if west { 15. } else { 20. }, 0x8c785f),
            (
                0.,
                vec2(-6400., -800.),
                if west { 22. } else { 17. },
                0x756e67,
            ),
            (7200., MILL, if west { 19. } else { 13. }, 0x80735d),
        ] {
            let p = vec2(-9600., gate) * sign;
            let dir = (destination * sign - p).normalize();
            let [a, b] = [p + dir * 29., p + dir * (113. + depth * 3.)];
            if gate == 0. {
                lay_by(art, b, a, depth, paint);
            } else {
                lay_by(art, a, b, depth, paint);
            }
        }
        // Wagon bays on the outgoing industrial road, well short of
        // either town. Stained timber to the west, iron oxide to the east.
        let mill = MILL * sign;
        let along = (WEST * sign - mill).normalize();
        let ink = if west { 0x8b7059 } else { 0x795b4f };
        lay_by(art, mill + along * 68., mill + along * 201., 21., ink);
    }
}

// Seat the loading strips in the gap between the pump platform and the
// approach. Leave the ramp in the middle open on either bank orientation.
fn waterworks(art: &mut Inlay<'_>) {
    let map = art.board.map;
    let unit = METRES / art.board.scale;
    for (lake, lane) in map.reservoirs.iter().zip(map.plant_lanes()) {
        let gate = lane[0] * unit;
        let landward = (gate - Vec2::from(lake.dam(art.board.scale)) * unit).normalize();
        let span = if lake.metropolitan { 81. } else { 49. };
        let west = gate.x < 0.;
        let ink = if west { 0x867761 } else { 0x696765 };
        let at = |x, d| gate + Vec2::X * x + landward * d;
        for side in [-1., 1.] {
            let length = span * if side == landward.y { 1. } else { 0.64 };
            let start = side * 8.;
            let end = side * length;
            art.quad(
                [at(start, -18.), at(start, 4.), at(end, -1.), at(end, -18.)],
                0.085,
                ink,
            );
            art.strip(at(start, -16.), at(end, -16.), 2., 0.099, tint(ink, 0.69));
            if lake.metropolitan {
                for i in 1..=3 {
                    let x = start + (end - start) * i as f32 * 0.22;
                    art.strip(at(x, -13.), at(x, -3.), 0.85, 0.111, 0xb39d73);
                }
            }
        }
    }
}

#[test]
fn paving_leaves_the_keep_garden_orchard_and_fort_glades_clear() {
    let board = Board::new(4);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for (place, centre, radius) in [
        ("Vigil Keep garden", vec2(-7280., -5310.), 62.),
        ("Bitter Pear orchard", vec2(-5550., -6630.), 25.),
        ("The March", vec2(-4905., -1042.), 68.),
        ("Pike Gate", vec2(4905., 1042.), 68.),
    ] {
        assert!(
            land.points
                .iter()
                .all(|&[x, _, z]| (vec2(x, z) * METRES).distance(centre) > radius),
            "stone laid across {place}"
        );
    }
}

#[test]
fn each_junction_fits_between_the_road_edges_and_the_nearby_fields() {
    let board = Board::new(4);
    for site in board.map.zones.iter() {
        let mut land = Batch::default();
        let centre = Vec2::from(site.pos) * METRES / board.scale;
        junction(
            &mut Inlay {
                board: &board,
                land: &mut land,
            },
            centre,
            ASHLAR,
        );
        assert!(!land.points.is_empty(), "missing junction at {}", site.name);
        for [x, _, z] in land.points {
            let p = vec2(x, z) * METRES;
            assert!(
                p.distance(centre) < 92. && prepared(p),
                "oversized turn at {}",
                site.name
            );
        }
    }
}

#[test]
fn every_ring_and_outer_fort_has_a_paved_approach() {
    let board = Board::new(4);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for site in board.map.zones.iter() {
        let centre = Vec2::from(site.pos) * METRES / board.scale;
        assert!(prepared(centre), "crops in {} forecourt", site.name);
        assert!(
            land.points
                .iter()
                .any(|&[x, _, z]| (vec2(x, z) * METRES).distance(centre) < 85.),
            "missing pavement at {}",
            site.name
        );
    }
}
