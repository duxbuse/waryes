//! Gate courts and the avenue between the two royal districts.
use super::*;
use industry::beam;
mod commons;

const BRONZE: u32 = 0xc79951;
const CHALK: u32 = 0xd8c29d;
const SLATE: u32 = 0x47454a;
const GARDENS: [(Vec2, f32, bool); 2] = [
    (vec2(275., 176.), 18., true),
    (vec2(218., 238.), 15., false),
];

pub(in crate::terrain::regions) fn draw(board: &Board, geo: &mut Geometry) {
    for (centre, gate, end) in [
        (WEST, vec2(-3563., -186.), vec2(-3610., 0.)),
        (-WEST, vec2(3540., 170.), -WEST),
        (CITADEL, vec2(1218., 822.), CITADEL),
        (BEACON, vec2(-1330., -838.), BEACON),
    ] {
        court(board, &mut geo.land, centre);
        flanks(board, geo, gate, end);
    }
    avenue(board, geo);
    gardens(board, geo);
    commons::draw(board, &mut geo.land);
    landing::draw(board, &mut geo.land, None);
    mill_common(board, &mut geo.land);
}

// Inlaid bronze compass in the pavement, flanked by two courses of
// jointed granite. Keep the flag on a quiet centre of dark stone.
fn court(board: &Board, land: &mut Batch, centre: Vec2) {
    let at = |i: f32, r| (centre + Vec2::from_angle(i * TAU / 40.) * r) / METRES;
    for i in 0..40 {
        let a = i as f32;
        let b = a + 1.;
        let colour = mix(
            0x716660,
            0x968878,
            byte(pattern(ivec2(i, centre.x as i32)), 1),
        );
        for (r, s, ink) in [
            (0., 10., SLATE),
            (10., 10.9, BRONZE),
            (10.9, 18., 0x625b58),
            (18., 19., CHALK),
            (19., 22., SLATE),
            (22., 24., 0x39393c),
        ] {
            board.drape(land, [at(a, r), at(b, r), at(b, s), at(a, s)], 0.64, ink);
        }
        board.drape(
            land,
            [
                at(a + 0.04, 19.),
                at(b - 0.04, 19.),
                at(b - 0.04, 21.8),
                at(a + 0.04, 21.8),
            ],
            0.68,
            colour,
        );
        if i % 5 == 0 {
            let p = at(a, if i % 10 == 0 { 18. } else { 15. });
            for (s, ink) in [(-1., CHALK), (1., BRONZE)] {
                board.drape(land, [p, p, at(a + s, 11.), at(a, 11.)], 0.69, ink);
            }
        }
    }
}

// Step the walls down from the existing gatehouses to lamp piers.
// Short runs have their own foundations as the drive crests the slope.
fn flanks(board: &Board, geo: &mut Geometry, gate: Vec2, end: Vec2) {
    let u = (gate - end).normalize();
    let v = u.perp();
    let start = geo.land.points.len();
    for s in [-1., 1.] {
        let at = |d: f32, t: f32| end + u * d + v * (t * s);
        let foot = |d: f32, h: f32| {
            let p = at(d, 17.);
            point(p, board.surface(p / METRES) * METRES + h)
        };
        let clear = |p: Vec2| {
            let q = p * (board.scale / METRES);
            ![false, true]
                .iter()
                .any(|&local| near_lane(board.map, q, local, 7. * board.scale / METRES))
                && board.map.structure_at(q.into()).is_none()
        };
        let mut first = true;
        for j in 0..8 {
            let d = 43. + j as f32 * 10.;
            if ![d, d + 10.].iter().all(|&t| clear(at(t, 17.))) {
                continue;
            }
            let height = 3. + (j / 3) as f32 * 1.35;
            for (y, w, h, ink) in [
                (height * 0.5 - 1., 6., height + 2., 0x837569),
                (height, 6.7, 1., CHALK),
                (height + 0.75, 5., 0.55, SLATE),
            ] {
                beam(&mut geo.land, foot(d, y), foot(d + 10., y), w, h, ink);
            }
            for t in [1., 6.] {
                beam(
                    &mut geo.land,
                    foot(d + t, height + 1.8),
                    foot(d + t + 3., height + 1.8),
                    5.,
                    1.7,
                    GRAVEL,
                );
            }
            if first || j == 5 {
                first = false;
                let base = foot(d + 2., 0.);
                for (h, r, top, height, ink) in [
                    (-2., 6., 5., 5., BASALT),
                    (3., 4.7, 4., 7., ASHLAR),
                    (10., 5., 5., 1., CHALK),
                    (11., 3.8, 2.4, 1.8, SLATE),
                    (16., 3.1, 0.2, 3., 0x41766f),
                ] {
                    geo.land.taper(
                        (base + Vec3::Y * h) / METRES,
                        r / METRES,
                        top / METRES,
                        height / METRES,
                        8,
                        ink,
                    );
                }
                geo.fire.taper(
                    (base + Vec3::Y * 12.8) / METRES,
                    1.9 / METRES,
                    1.9 / METRES,
                    3.2 / METRES,
                    8,
                    0xffbc60,
                );
            }
        }
    }
    geo.land.architecture(start, board.id);
    let mut art = Inlay {
        board,
        land: &mut geo.land,
    };
    for j in 0..16 {
        let p = end + u * (28. + j as f32 * 6.);
        art.strip(
            p,
            p + u * 5.65,
            22.,
            0.204,
            if j % 4 == 0 { GRAVEL } else { ASHLAR },
        );
        for offset in [-10., 10.] {
            let a = p + v * offset;
            art.strip(a, a + u * 5.65, 1.4, 0.217, BASALT);
        }
    }
}

// The outer approach follows one bank of the road. Paired pavements
// take over between the city gates, clear of junctions and the railway.
const ENTRY: Vec2 = vec2(-9600., 0.);
const BEND: Vec2 = vec2(-6400., -800.);

pub(super) fn reserved(p: Vec2) -> bool {
    if p.y.abs() > 1030. {
        return false;
    }
    let q = if p.x > 0. { -p } else { p };
    // The orchards have their own gates, hedge and driveways. Keep
    // the high roadside bank clear on both sides of these two entrances.
    if q.distance_squared(vec2(-2800., 90.)) < 188. * 188. {
        return true;
    }
    [ENTRY, BEND, WEST, BEACON, Vec2::ZERO]
        .array_windows()
        .any(|&[a, b]| {
            let d = q - roads::project(q, a, b);
            d.length_squared() < 27. * 27. && (a == BEACON || (b - a).perp_dot(d) > 0.)
        })
}

fn avenue(board: &Board, geo: &mut Geometry) {
    boulevard(board, geo, BEACON, CITADEL, true);
    for sign in [-1., 1.] {
        for &[a, b] in [ENTRY, BEND, WEST, BEACON].array_windows() {
            boulevard(board, geo, a * sign, b * sign, false);
        }
    }
}

fn boulevard(board: &Board, geo: &mut Geometry, from: Vec2, to: Vec2, city: bool) {
    let u = (to - from).normalize();
    let n = (from.distance(to) / 32.) as i32;
    let scale = board.scale / METRES;
    for s in [-1., 1.] {
        if !city && s < 0. {
            continue;
        }
        let v = u.perp() * s;
        for i in 2..n - 1 {
            let p = from + u * (32. * i as f32) + v * 21.;
            let q = p * scale;
            if !open(board, p, 7.)
                || near_lane(board.map, q, true, 16. * scale)
                || near_lane(board.map, q, false, 7. * scale)
                || board.rail_intersects(Rect::from_center_size(q, Vec2::splat(44. * scale)), 0.)
                || board.shore(p / METRES) < 20. / METRES
            {
                continue;
            }
            let key = pattern(p.as_ivec2());
            let walk = p - v * 5.;
            let mut art = Inlay {
                board,
                land: &mut geo.land,
            };
            let paving = if city {
                ASHLAR
            } else {
                mix(0x827256, 0x9a876d, byte(key, 1))
            };
            for (d, w, h, ink) in [
                (0., 9., 0.146, 0x71665e),
                (0., 7., 0.161, paving),
                (-2.7, 1.4, 0.173, if city { CHALK } else { GRAVEL }),
            ] {
                let a = walk + v * d - u * 16.;
                art.strip(a, a + u * 31.8, w, h, ink);
            }
            if city {
                for j in 0..8 {
                    let a = walk + u * (j as f32 * 4. - 15.95) - v * 1.7;
                    art.strip(a, a + v * 4.9, 0.21, 0.182, BASALT);
                }
                // An open bay through the parapet connects each garden
                // to the pavement. Keep its entrance clear of the lamps.
                if GARDENS.iter().any(|&(site, _, _)| {
                    let garden = if p.x > 0. { site } else { -site };
                    let d = garden - p;
                    d.dot(u).abs() < 16. && d.dot(v) > 0. && d.dot(v) < 37.
                }) {
                    art.strip(p - u * 14., p + u * 14., 4., 0.183, GRAVEL);
                    continue;
                }
                let a = p - u * 12.;
                art.strip(a, a + u * 24., 6., 0.167, SLATE);
                art.strip(a + u, a + u * 23., 4.6, 0.18, 0x52613d);
            }
            // Distances on the outer road were once marked by small
            // obelisks. The old stone parapet survives in short runs.
            let landmark = i % 5 == 2;
            if city || (byte(key, 1) > 0.62 && !landmark) {
                let foot = |d: f32, h: f32| {
                    let a = p + u * d;
                    point(a, board.surface(a / METRES) * METRES + h)
                };
                let length = if city { 11. } else { 7. + byte(key, 0) * 7. };
                for (h, w, height, ink) in [
                    (0.35, 2.5, 1.7, BASALT),
                    (1.3, 2.8, 0.5, GRAVEL),
                    (2.45, 2., 0.5, CHALK),
                ] {
                    beam(
                        &mut geo.land,
                        foot(-length, h),
                        foot(length, h),
                        w,
                        height,
                        ink,
                    );
                }
                for x in [-1_f32, -0.75, -0.5, -0.25, 0., 0.25, 0.5, 0.75, 1.] {
                    let r = if x.abs() == 1. { 2.5 } else { 0.8 };
                    geo.land.block(
                        foot(length * x, 1.8) / METRES,
                        vec3(r, 1.8, r) / METRES,
                        ASHLAR,
                    );
                }
            }
            if landmark || city && i % 2 == 0 {
                let base = point(p / METRES, board.surface(p / METRES));
                for (h, r, top, height, ink) in [
                    (-1., 3.6, 3., 4., BASALT),
                    (3., 3.1, 3.1, 0.85, CHALK),
                    (3.85, 2.1, 1.4, 7., ASHLAR),
                    (10.85, 2.4, 2.4, 1.1, BRONZE),
                    (14.45, 2.6, 0.15, 3.5, 0x39615d),
                ] {
                    geo.land.taper(
                        base + Vec3::Y * (h / METRES),
                        r / METRES,
                        top / METRES,
                        height / METRES,
                        6,
                        ink,
                    );
                }
                geo.fire.taper(
                    base + Vec3::Y * (11.95 / METRES),
                    1.5 / METRES,
                    1.5 / METRES,
                    2.5 / METRES,
                    6,
                    0xffc271,
                );
            } else if city || byte(key, 3) > 0.44 {
                board.plant_tree(
                    &mut geo.land,
                    p / METRES,
                    (13. + byte(key, 2) * 8.) / METRES,
                    4.7 / METRES,
                    mix(0x2d4840, 0x6e7a41, byte(key, 1)),
                    Species::Poplar,
                );
            }
        }
    }
}

#[test]
fn royal_road_has_markers_on_each_approach_outside_the_capital() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    avenue(&board, &mut geo);
    for end in [vec2(-9600., 0.), vec2(-6400., -800.), WEST] {
        for sign in [-1., 1.] {
            let centre = (end + vec2(440., 0.)) * sign;
            assert!(
                geo.land.points.iter().any(|&[x, y, z]| {
                    let p = vec2(x, z);
                    (y - board.surface(p)) * METRES > 3. && (p * METRES).distance(centre) < 300.
                }),
                "missing relief near {centre}"
            );
        }
    }
}

#[test]
fn civic_gardens_connect_the_inner_lots_and_tithefield_to_the_roads() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    gardens(&board, &mut geo);
    for site in [vec2(275., 176.), vec2(218., 238.), vec2(-2800., 90.)] {
        assert!(
            geo.land
                .points
                .iter()
                .any(|&[x, _, z]| (vec2(x, z) * METRES).distance(site) < 25.),
            "missing garden approach at {site}"
        );
    }
}

// The route through town includes streets whose endpoints do not appear
// in the highway network. Test the actual segments before placing trees.
fn open(board: &Board, p: Vec2, r: f32) -> bool {
    let q = p * (board.scale / METRES);
    let buffer = r * (board.scale / METRES);
    let street = (maps::STREET_WIDTH * 0.5 + buffer) / board.scale;
    !near_lane(board.map, q, false, buffer)
        && !near_lane(board.map, q, true, buffer)
        && board.map.structure_at(q.into()).is_none()
        && !board.rail_intersects(Rect::from_center_size(q, Vec2::splat(2. * buffer)), 0.)
        && !board
            .map
            .town_streets
            .iter()
            .flat_map(maps::TownStreets::segments)
            .any(|[a, b]| {
                roads::project(p / METRES, a, b).distance_squared(p / METRES) < street * street
            })
}

fn gardens(board: &Board, geo: &mut Geometry) {
    for sign in [-1., 1.] {
        // A fountain and an open rose pergola face one another on the
        // two banks of the capital avenue.
        for (site, radius, fountain) in GARDENS {
            let p = site * sign;
            let street = roads::connection(board.map, p);
            let u = (street - p).normalize();
            let v = u.perp();
            let mut art = Inlay {
                board,
                land: &mut geo.land,
            };
            let through = !fountain && sign > 0.;
            // The station walk passes under this trellis. Keep both
            // entrances open between the roses and the outer posts.
            if through {
                for end in [vec2(195., 219.), vec2(267., 293.)] {
                    let rim = p + (end - p).normalize() * (radius + 1.);
                    art.strip(p, rim, 7.8, 0.184, 0x746752);
                    art.strip(p, rim, 5.8, 0.186, 0xad9974);
                }
            }
            let entry = p + u * radius * 0.43;
            art.strip(entry, street, 9., 0.187, BASALT);
            art.strip(entry, street, 7.5, 0.196, CHALK);
            let steps = (entry.distance(street) / 3.).round().max(1.);
            for i in 0..steps as i32 {
                let a = entry.lerp(street, (i as f32 + 0.5) / steps);
                art.strip(a - v * 3., a + v * 3., 0.42, 0.205, ASHLAR);
            }
            for j in 0..24 {
                let at = |k: i32, r: f32| p + Vec2::from_angle(k as f32 * TAU / 24.) * r;
                let band = |r, t| [at(j, r), at(j + 1, r), at(j + 1, t), at(j, t)];
                for (a, b, ink) in [
                    (0., 0.54, ASHLAR),
                    (0.54, 0.64, CHALK),
                    (0.64, 0.94, 0x506338),
                    (0.94, 1., GRAVEL),
                ] {
                    art.quad(band(radius * a, radius * b), 0.181, ink);
                }
                let bed = at(j, radius * 0.81);
                if (bed - p).dot(v).abs() > 5.
                    && (!through || (bed - p).dot(u).abs() > 7.)
                    && open(board, bed, 2.)
                {
                    board.thicket(
                        art.land,
                        bed / METRES,
                        2.35 / METRES,
                        pattern(bed.as_ivec2()),
                    );
                    let root = point(bed / METRES, board.surface(bed / METRES));
                    for x in [-1., 1.] {
                        art.land.taper(
                            root + vec3(x, 1.2, 0.) / METRES,
                            1.1 / METRES,
                            0.65 / METRES,
                            1.2 / METRES,
                            5,
                            if j % 3 == 0 { 0xe4a953 } else { 0xb3524b },
                        );
                    }
                }
            }
            if fountain {
                let foot = point(p / METRES, board.surface(p / METRES));
                for (y, r, top, h, ink) in [
                    (-1., 8., 8., 2., BASALT),
                    (1., 8.2, 8.2, 0.5, CHALK),
                    (1.5, 7., 7., 0.15, 0x357c86),
                    (1.65, 3.2, 1.3, 3., GRAVEL),
                    (4.65, 1.3, 4.7, 2., ASHLAR),
                    (6.65, 4.2, 4.2, 0.15, 0x4a9e9b),
                    (6.8, 1.2, 0., 5., BRONZE),
                ] {
                    geo.land.taper(
                        foot + Vec3::Y * (y / METRES),
                        r / METRES,
                        top / METRES,
                        h / METRES,
                        16,
                        ink,
                    );
                }
            } else {
                // A timber trellis spans the walk, open to the sky.
                let base = board.surface(p / METRES) * METRES;
                let at = |x: f32, z: f32, h: f32| point(p + u * x + v * z, base + h);
                for z in [-5., 5.] {
                    for x in [-7., 0., 7.] {
                        if through && x == 0. {
                            continue;
                        }
                        geo.land.taper(
                            at(x, z, -2.) / METRES,
                            1.4 / METRES,
                            0.85 / METRES,
                            9. / METRES,
                            6,
                            GRAVEL,
                        );
                    }
                    beam(&mut geo.land, at(-9., z, 7.), at(9., z, 7.), 1., 1., BASALT);
                }
                for j in -4..=4 {
                    let x = j as f32 * 2.;
                    beam(
                        &mut geo.land,
                        at(x, -6., 8.),
                        at(x, 6., 8.),
                        1.,
                        1.,
                        0x855a42,
                    );
                }
            }
        }
        // The four walks commemorate different eras of the keep.
        for (walk, angle) in [-141_f32, 11., 107., 164.].into_iter().enumerate() {
            let u = Vec2::from_angle(angle.to_radians()) * sign;
            let v = u.perp();
            let p = WEST * sign;
            let mut art = Inlay {
                board,
                land: &mut geo.land,
            };
            for s in [-1., 1.] {
                let a = p + u * 51.;
                let b = p + u * 115. + v * s * 19.;
                art.strip(a, b, 4., 0.141, 0x978868);
                for i in 0..5 {
                    let q = a.lerp(b, (i as f32 + 1.) / 5.) + v * s * 3.;
                    if open(board, q, 7.) {
                        let key = pattern(q.as_ivec2());
                        board.thicket(art.land, q / METRES, 4. / METRES, key);
                        if i % 2 == 0 {
                            board.plant_tree(
                                art.land,
                                q / METRES,
                                (11. + byte(key, 0) * 7.) / METRES,
                                5. / METRES,
                                0x4d623c,
                                Species::Poplar,
                            );
                        }
                    }
                }
            }
            let centre = p + u * 85.;
            let at = |r: f32| centre + u * r;
            // A broken colonnade, a pair of bronze urns, a reflecting
            // pool and the old signal spire. Keep each on its own footing.
            let mut monument = |offset, sides, courses: &[(f32, f32, f32, u32)]| {
                let q = at(offset);
                if !open(board, q, 6.) {
                    return;
                }
                let mut foot = point(q / METRES, board.surface(q / METRES) - 1. / METRES);
                for &(radius, top, height, ink) in courses {
                    art.land.taper(
                        foot,
                        radius / METRES,
                        top / METRES,
                        height / METRES,
                        sides,
                        ink,
                    );
                    foot.y += height / METRES;
                }
            };
            match walk {
                0 => {
                    for (offset, h) in [(-11., 4.), (-5., 8.), (6., 2.), (12., 5.)] {
                        monument(
                            offset,
                            8,
                            &[
                                (2.7, 2.7, 2., BASALT),
                                (1.85, 1.6, h, CHALK),
                                (1.62, 1.6, 0.3, ASHLAR),
                            ],
                        );
                    }
                }
                1 => {
                    for side in [-1., 1.] {
                        monument(
                            side * 8.,
                            10,
                            &[
                                (4., 3.2, 3., ASHLAR),
                                (2.6, 1.5, 3., CHALK),
                                (1.5, 3.5, 2.9, BRONZE),
                                (3.5, 2.8, 1., 0x42776a),
                            ],
                        );
                    }
                }
                2 => {
                    monument(
                        0.,
                        18,
                        &[
                            (5.9, 5.9, 2.5, BASALT),
                            (5.9, 5.7, 0.6, CHALK),
                            (5., 5., 0.15, 0x388185),
                            (1.1, 0.25, 4., BRONZE),
                        ],
                    );
                }
                _ => {
                    monument(
                        0.,
                        4,
                        &[
                            (5.8, 5.8, 2., BASALT),
                            (5.4, 4.5, 2.3, CHALK),
                            (3.5, 2.5, 10., ASHLAR),
                            (2.6, 2.6, 0.85, BRONZE),
                            (2.6, 0., 4., 0x387361),
                        ],
                    );
                }
            }
            if open(board, centre, 7.) {
                let reach = [15., 13., 8., 10.][walk];
                art.strip(at(-reach), at(reach), 10., 0.145, ASHLAR);
                art.strip(
                    at(-reach + 0.85),
                    at(reach - 0.85),
                    8.4,
                    0.153,
                    if walk == 1 { 0x62733e } else { GRAVEL },
                );
            }
        }
        orchard(board, geo, vec2(-2800., 90.) * sign);
    }
}

// The tithe orchard follows the last bent feeder into town. Narrow
// wheel tracks and a split fence lead out between the apple rows.
fn orchard(board: &Board, geo: &mut Geometry, site: Vec2) {
    let centre = roads::connection(board.map, site);
    let u = (roads::connection(board.map, site + Vec2::X * 50.) - centre).normalize();
    let v = u.perp();
    let mut art = Inlay {
        board,
        land: &mut geo.land,
    };
    for (side, offset) in [(-1., 31.), (1., -84.)] {
        let at = |x: f32, y: f32| centre + u * (x + offset) + v * y * side;
        // Wear fans out at the road, then divides behind the field gate.
        // Keep the two outer runs short of the first trees and below the road.
        let mut lane = |path: &[Vec2], lift: f32| {
            let start = art.land.points.len();
            let section = |i: usize| {
                let p = path[i.saturating_sub(1)];
                let q = path[(i + 1).min(path.len() - 1)];
                let cross = (q - p).normalize().perp();
                let half = if i == 0 {
                    4.8
                } else if i + 1 == path.len() {
                    1.95
                } else {
                    3.3
                };
                let wear = if i + 1 == path.len() { 0.34 } else { 1. };
                [-half, -1.94, -0.97, 0.97, 1.94, half].map(|w| path[i] + cross * w * wear)
            };
            for i in 0..path.len() - 1 {
                let (a, b) = (section(i), section(i + 1));
                for k in 0..5 {
                    let ink = if k == 1 || k == 3 {
                        0xb39860
                    } else if k == 2 {
                        0x8c713f
                    } else {
                        0x967943
                    };
                    let mark = art.land.points.len();
                    art.quad([a[k], a[k + 1], b[k + 1], b[k]], lift, ink);
                    if i + 2 == path.len() {
                        // Let each rut narrow and disappear independently.
                        let to = path[i + 1];
                        let fade = (to - path[i]).length();
                        for (p, c) in art.land.points[mark..]
                            .iter()
                            .zip(&mut art.land.colors[mark..])
                        {
                            c[3] = blend((Vec3::from(*p).xz() * METRES - to).length() / fade);
                        }
                    }
                }
            }
            art.land.gravel(start, board.id);
        };
        let gate = roads::connection(board.map, at(0., 0.));
        if side > 0. {
            lane(
                &[
                    gate,
                    at(0., 14.),
                    at(1., 19.),
                    at(6., 23.),
                    at(16., 25.),
                    at(34., 24.),
                    at(47., 25.),
                    at(55., 30.),
                ],
                0.29,
            );
        } else {
            lane(
                &[
                    gate,
                    at(0., 14.),
                    at(0., 25.),
                    at(-1.6, 41.),
                    at(-1.4, 52.),
                    at(0., 65.),
                ],
                0.29,
            );
        }
        for hand in [-1., 1.] {
            if side > 0. && hand > 0. {
                continue;
            }
            let length = if hand == side { 60. } else { 39. };
            lane(
                &[
                    at(0., 20.),
                    at(hand * 5., 23.),
                    at(hand * 13., 24.5),
                    at(hand * 26., 24.),
                    at(hand * (length - 8.), 22.5),
                    at(hand * length, 22.),
                ],
                0.265,
            );
        }
        // The oldest rows grow to the back hedge. Newer rows trail off
        // on the rocky side; break the soil under each canopy separately.
        for j in -4_i32..=4 {
            if j == 0 || (j == -4 && side > 0.) {
                continue;
            }
            let x = j as f32 * 15.;
            let root = pattern(at(x, 31.).as_ivec2());
            let count = if j.abs() == 4 {
                2
            } else if j.abs() == 3 || root.is_multiple_of(3) {
                3
            } else {
                4
            };
            for k in 0..count {
                let z = 35. + k as f32 * 14.5;
                let key = pattern(at(x, z).as_ivec2());
                let p = at(
                    x + 3.2 * (byte(key, 2) - 0.5),
                    z + 3.5 * (byte(key, 3) - 0.5),
                );
                if !open(board, p, 7.) || byte(key, 0) < 0.055 {
                    continue;
                }
                let radius = 3.6 + 2.4 * byte(key, 1);
                let colour = mix(0x657240, 0x978649, byte(root, 1));
                for s in [-1., 1.] {
                    let left = p - v * 6.8;
                    let right = p + v * 6.8;
                    let outward = u * s * (radius + 0.8);
                    basin::grade(
                        &mut art,
                        [left, right, right + outward * 0.88, left + outward],
                        [Some(colour), None],
                        0.146,
                    );
                }
                board.plant_tree(
                    art.land,
                    p / METRES,
                    (8.5 + byte(key, 1) * 6.7) / METRES,
                    radius / METRES,
                    tint(
                        if side > 0. { 0x667837 } else { 0x71864d },
                        0.83 + 0.34 * byte(key, 0),
                    ),
                    Species::Apple,
                );
            }
        }
        let cart = at(-side * 0.4, 57.);
        if side > 0. {
            for (x, y, height) in [
                (50., 29., 1.7),
                (53., 30., 1.7),
                (56., 30., 3.2),
                (50., 32., 1.7),
            ] {
                let p = at(x, y);
                if !open(board, p, 2.) {
                    continue;
                }
                let pos = p / METRES;
                let foot = point(pos, board.surface(pos));
                for (lift, w, h, paint) in [
                    (height * 0.5, 2.65, height, 0x936433),
                    (height, 2.78, 0.18, 0xc99454),
                    (height + 0.16, 2.19, 0.22, 0x9d4727),
                ] {
                    art.land.block(
                        foot + Vec3::Y * lift / METRES,
                        vec3(w, h, w) / METRES,
                        paint,
                    );
                }
            }
        } else if open(board, cart, 5.) {
            board.hay_cart(art.land, cart / METRES, v * side);
        }
        for s in [-1., 1.] {
            let end = if s == side { 63. } else { 51. };
            let edge = [at(s * 6., 17.), at(s * end, 18.)];
            board.fence(
                art.land,
                edge.map(|p| p / METRES),
                Fence::Braced,
                pattern(centre.as_ivec2()),
                None,
            );
            let post = edge[0] / METRES;
            if open(board, edge[0], 1.5) {
                let base = point(post, board.surface(post));
                art.land.block(
                    base + Vec3::Y * 1.28 / METRES,
                    vec3(1.5, 3.2, 1.5) / METRES,
                    0x60402b,
                );
                art.land.block(
                    base + Vec3::Y * 2.97 / METRES,
                    vec3(1.75, 0.4, 1.75) / METRES,
                    CHALK,
                );
            }
            // Thorn hedge at the open ends, with a break for each gate.
            for i in 0..9 {
                let p = edge[0].lerp(edge[1], 0.14 + 0.105 * i as f32);
                let k = pattern(p.as_ivec2());
                if !k.is_multiple_of(5) && open(board, p, 3.) {
                    board.thicket(art.land, p / METRES, (1.55 + byte(k, 0) * 1.2) / METRES, k);
                }
            }
        }
    }
}

#[test]
fn tithe_orchards_have_open_entrances_and_branching_cart_lanes() {
    let board = Board::new(4);
    for sign in [-1., 1.] {
        let site = vec2(-2800., 90.) * sign;
        let centre = roads::connection(board.map, site);
        let u = (roads::connection(board.map, site + Vec2::X * 50.) - centre).normalize();
        let mut geo = Geometry::default();
        orchard(&board, &mut geo, site);
        for (side, offset) in [(-1., 31.), (1., -84.)] {
            let mut branches = [false; 2];
            let mut gate = false;
            for &[x, y, z] in &geo.land.points {
                let p = vec2(x, z);
                let delta = p * METRES - centre;
                let along = delta.dot(u) - offset;
                let across = delta.dot(u.perp()) * side;
                let h = (y - board.surface(p)) * board.scale;
                if (0.18..0.36).contains(&h) {
                    if (-0.1..3.).contains(&across) && along.abs() < 10. {
                        gate = true;
                    }
                    if (18.0..36.).contains(&across) && (34.0..65.).contains(&along.abs()) {
                        branches[usize::from(along > 0.)] = true;
                    }
                }
                if (0.0..19.).contains(&across) && along.abs() < 4.5 {
                    assert!(h < 0.4, "blocked cart lane at {p}");
                }
            }
            assert!(
                gate && branches == [true, true],
                "orchard {site} side {side}, gate {gate} rows {branches:?}"
            );
        }
    }
}

#[test]
fn garden_walks_have_a_break_in_the_avenue_parapet() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    avenue(&board, &mut geo);
    for p in [vec2(275., 176.), vec2(218., 238.)] {
        let street = roads::connection(board.map, p);
        for &[x, y, z] in &geo.land.points {
            let q = vec2(x, z);
            if (y - board.surface(q)) * METRES > 1. {
                assert!(
                    roads::project(q * METRES, p, street).distance(q * METRES) > 3.,
                    "obstruction at {}",
                    q * METRES
                );
            }
        }
    }
}

#[test]
fn capital_chart_separates_both_exchange_districts_from_the_hills() {
    let board = Board::new(4);
    let mut land = Batch::default();
    board.capital_chart(&mut land, 14.);
    for sign in [-1., 1.] {
        let centre = vec2(-600., 600.) * sign;
        assert!(
            land.points
                .iter()
                .any(|&p| (Vec3::from(p).xz() * METRES).distance(centre) < 120.)
        );
    }
}

// At theatre scale thousands of little roof faces average into pasture.
// Pick out the actual occupied city blocks in warm stone, slate and
// oxidised copper. Leave the surrounding villages and rail reserve alone.
impl Board {
    pub(in crate::terrain) fn capital_chart(&self, land: &mut Batch, pixel: f32) {
        if pixel < 7. {
            return;
        }
        landing::draw(self, land, Some(pixel));
        let districts = self.map.districts(self.id);
        let far = blend((pixel - 6.) / 8.);
        for (i, town) in self.map.buildings.iter().enumerate() {
            let p = Vec2::from(town.pos) / self.scale;
            if p.abs().max_element() > 8. {
                continue;
            }
            let layout = districts.layout(i);
            for block in layout.blocks.iter().chain(&layout.suburbs) {
                let tint = match block.kind {
                    b'p' => 0x415a45,
                    b'i' | b'w' | b'f' | b't' => 0x705043,
                    b'x' | b'o' | b'h' => 0xcc9561,
                    b'c' | b'b' | b'm' | b's' => 0x8b7769,
                    _ => continue,
                };
                let edge = block.edge.map(|q| q.lerp(block.centre, 0.035));
                self.drape(land, edge, 0.93, mix(0x847362, 0xd1b993, far));
                let inset = edge.map(|q| q.lerp(block.centre, 0.13));
                self.drape(land, inset, 1.01, mix(0x82776e, tint, far));
            }
        }
        // Continuous planted margins pick the diagonal royal avenue out
        // from the smaller roads. Highway paint remains above the verges.
        let normal = (CITADEL - BEACON).normalize().perp();
        let mut art = Inlay { board: self, land };
        for s in [-1., 1.] {
            let offset = normal * s * pixel * 2.2;
            art.strip(
                BEACON + offset,
                CITADEL + offset,
                pixel * 2.1,
                1.04,
                0x34483f,
            );
            let offset = offset * 1.31;
            art.strip(
                BEACON + offset,
                CITADEL + offset,
                pixel * 0.78,
                1.08,
                0xe6c996,
            );
        }
    }
}

// On the west side the mowing passes turn before the uneven edge. Fade
// the stubble into each headland with the actual ground shade below it.
fn mill_hayfield(art: &mut Inlay<'_>, mill: Vec2) {
    let board = art.board;
    let at = |u: f32, v: f32| {
        let x = -104. + 47. * u - 2.4 * v + (0.8 + u) * (v * 4.5).sin();
        let top = -6. - 2.6 * u + 1.7 * (u * 7.).sin();
        let bottom = 32. + 7. * u + 1.5 * (u * 6.).sin();
        mill + vec2(x, top + v * (bottom - top))
    };
    let begin = art.land.points.len();
    for i in 0..12 {
        let u = i as f32 / 12.;
        let next = (i + 1) as f32 / 12.;
        let cut = if i < 5 {
            0xa58b47
        } else if i % 2 == 0 {
            0x787a3f
        } else {
            0x929248
        };
        let shade = tint(cut, 0.94 + 0.09 * byte(pattern(ivec2(i, -72)), 1));
        for j in 0..8 {
            let a = j as f32 / 8.;
            let b = (j + 1) as f32 / 8.;
            let plot = [at(u, a), at(u, b), at(next, b), at(next, a)].map(|p| p / METRES);
            board.drape_surface(plot, 0.165, |tri| {
                let colours = tri.map(|p| {
                    let q = p.xz();
                    let d = q * METRES - mill;
                    let x = (d.x + 105.).min(-57. - d.x);
                    let z = (d.y + 7.).min(35. - d.y + (d.x + 85.) * 0.14);
                    let strength = blend((x.min(z) - 0.8) / 6.5);
                    mix(
                        board.rim_colour(q),
                        board.hillshade(q, p.y, shade),
                        strength * 0.91,
                    )
                });
                let normals = tri.map(|p| {
                    let g = board.gradient(p.xz());
                    vec3(-g.x, 1., -g.y).normalize()
                });
                art.land.shaded_tri(tri, colours, normals);
            });
        }
    }
    art.land.crop(begin);
    // Stagger the ends of the windrows where the mower doubled back.
    for i in 0..5 {
        let u = 0.435 + i as f32 * 0.108;
        let key = pattern(ivec2(i, 421));
        let start = 0.09 + 0.12 * byte(key, 0);
        let end = 0.79 + 0.14 * byte(key, 1);
        let pass = |j: i32| {
            let t = j as f32 / 7.;
            let p = at(u, start + t * (end - start));
            let w = 0.78 * blend(t.min(1. - t) * 3.8);
            [p - Vec2::X * w, p + Vec2::X * w]
        };
        for j in 0..7 {
            let [a, b] = pass(j);
            let [c, d] = pass(j + 1);
            board.crop(art.land, [a, b, d, c].map(|v| v / METRES), 0.184, 0xa19452);
        }
    }
    // The first swath has been gathered. Loose bales trail the cart,
    // with two small groups still waiting at the cut edge.
    for (u, v) in [
        (0.15, 0.24),
        (0.24, 0.31),
        (0.32, 0.23),
        (0.16, 0.54),
        (0.29, 0.66),
        (0.38, 0.63),
        (0.13, 0.8),
        (0.51, 0.82),
    ] {
        let p = at(u, v) / METRES;
        let key = pattern((p * METRES).as_ivec2());
        let r = (1.24 + 0.31 * byte(key, 0)) / METRES;
        let h = (1.7 + 0.45 * byte(key, 1)) / METRES;
        let foot = point(p, board.surface(p));
        art.land.taper(
            foot - Vec3::Y * (0.23 / METRES),
            r,
            r * 0.87,
            h + 0.23 / METRES,
            9,
            0xb38439,
        );
        art.land.taper(
            foot + Vec3::Y * h,
            r * 0.88,
            0.23 / METRES,
            0.36 / METRES,
            9,
            0xe3bf73,
        );
    }
}

// The turf bank and the split rails follow the same irregular boundary.
// Leave the east side open where the wagon turns off the village street.
fn mill_lane(art: &mut Inlay<'_>, mill: Vec2) {
    let board = art.board;
    let at = |x, z| mill + vec2(x, z);
    let boundary = [
        at(-47., 1.),
        at(-49., -8.),
        at(-61., -12.),
        at(-80., -11.),
        at(-96., -12.),
        at(-109., -7.),
        at(-110., 14.),
        at(-111., 29.),
        at(-104., 36.),
        at(-90., 38.),
        at(-68., 43.),
        at(-50., 43.),
        at(-46., 36.),
        at(-47., 16.),
    ];
    for &[a, b] in boundary.array_windows() {
        let seed = pattern(a.as_ivec2());
        board.fence(
            art.land,
            [a, b].map(|p| p / METRES),
            Fence::SplitRail,
            seed,
            None,
        );
        let n = (b - a).normalize().perp();
        let count = (a.distance(b) / 3.25).ceil() as i32;
        for i in 0..count {
            let key = pattern(ivec2(i, seed as i32));
            let edge = |t: f32| a.lerp(b, t / count as f32);
            let p = edge(i as f32);
            let q = edge(i as f32 + 1.);
            board.crop(
                art.land,
                [p - n * 1.9, p + n * 2.5, q + n * 2.5, q - n * 1.9].map(|v| v / METRES),
                0.16,
                0x5a6038,
            );
            let shrub = p.midpoint(q) + n * (1.9 * byte(key, 0) - 0.55);
            let r = 1.4 + byte(key, 1) * 1.12;
            if byte(key, 2) > 0.12 && open(board, shrub, r * 1.25) {
                board.thicket(art.land, shrub / METRES, r / METRES, key);
            }
        }
    }
    for (x, z, h) in [
        (-108., -5., 8.5),
        (-113., 23., 6.3),
        (-102., 38., 7.4),
        (-58., -10., 6.8),
    ] {
        let p = at(x, z);
        if open(board, p, 4.) {
            board.plant_tree(
                art.land,
                p / METRES,
                h / METRES,
                3.6 / METRES,
                0x596735,
                Species::Apple,
            );
        }
    }

    let gate = at(-47., 8.);
    let street = board
        .map
        .town_streets
        .iter()
        .flat_map(maps::TownStreets::segments)
        .map(|[a, b]| roads::project(gate, a * METRES, b * METRES))
        .min_by(|a, b| {
            a.distance_squared(gate)
                .total_cmp(&b.distance_squared(gate))
        })
        .expect("Mill has a village street");
    let lane = [
        street,
        gate,
        at(-50., 10.),
        at(-52., 15.),
        at(-53., 24.),
        at(-54., 31.),
        at(-57., 36.),
        at(-65., 38.),
        at(-76., 35.),
        at(-86., 31.),
    ];
    let edge = |i: usize, d: f32| {
        let p = lane[i.saturating_sub(1)];
        let q = lane[(i + 1).min(lane.len() - 1)];
        lane[i] + (q - p).normalize().perp() * d
    };
    let start = art.land.points.len();
    for i in 0..lane.len() - 1 {
        let next = i + 1;
        let width = |k| {
            if k == 0 {
                4.2
            } else if k + 1 == lane.len() {
                0.4
            } else {
                2.9
            }
        };
        let strip =
            |d: f32, w: f32, k: usize| [edge(k, d - w * width(k)), edge(k, d + w * width(k))];
        for (offset, w, lift, colour) in [
            (0., 1., 0.191, 0x89714a),
            (-1.57, 0.16, 0.209, 0xb99b66),
            (1.57, 0.16, 0.209, 0xbfa06d),
        ] {
            let [a, b] = strip(offset, w, i);
            let [c, d] = strip(offset, w, next);
            board.drape(art.land, [a, b, d, c].map(|p| p / METRES), lift, colour);
        }
    }
    art.land.gravel(start, board.id);
    if open(board, lane[4], 5.) {
        board.hay_cart(art.land, lane[4] / METRES, (lane[5] - lane[3]).normalize());
    }
}

// The common below Mill is split between a cutting meadow and the
// cooper's orchard. Give the cart a through path to the village street.
fn mill_common(board: &Board, land: &mut Batch) {
    let mill = vec2(-7200., 2800.);
    let mut art = Inlay { board, land };
    let at = |x, z| mill + vec2(x, z);
    mill_hayfield(&mut art, mill);
    mill_lane(&mut art, mill);
    // Rows in the orchard follow the falling ground, leaving a grass
    // aisle towards the garden and fewer trees on the rocky eastern edge.
    for i in 0..5 {
        let x = 37. + 12.5 * i as f32;
        let a = at(x, 24. + x * 0.063);
        let b = at(x + 3., 59. - (x - 69.).abs() * 0.28);
        art.strip(
            a,
            b,
            8.,
            0.162,
            if i % 2 == 0 { 0x798046 } else { 0x908644 },
        );
        for j in 0..3 {
            let h = pattern(ivec2(i, j + 97));
            let p = a.lerp(b, j as f32 * 0.43 + byte(h, 0) * 0.12);
            if h % 6 == 1 || !open(board, p, 5.) {
                continue;
            }
            let r = 3.3 + byte(h, 2) * 1.55;
            board.plant_tree(
                art.land,
                p / METRES,
                (7.8 + 3.1 * byte(h, 1)) / METRES,
                r / METRES,
                tint(0x758039, 0.74 + byte(h, 3) * 0.4),
                Species::Apple,
            );
        }
    }
    for (a, b) in [
        (at(30., 24.), at(32., 55.)),
        (at(32., 55.), at(69., 65.)),
        (at(69., 65.), at(98., 53.)),
    ] {
        board.fence(
            art.land,
            [a, b].map(|p| p / METRES),
            Fence::Braced,
            pattern(a.as_ivec2()),
            None,
        );
    }
}

#[test]
fn mill_has_working_plots_on_both_sides_of_the_town_green() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    draw(&board, &mut geo);
    for site in [vec2(-7270., 2812.), vec2(-7138., 2840.)] {
        assert!(
            geo.land
                .points
                .iter()
                .filter(|&&p| (Vec3::from(p).xz() * METRES - site).length() < 26.)
                .count()
                > 200,
            "empty plot at {site}"
        );
    }
}

#[test]
fn mill_meadow_has_a_living_boundary_with_a_cart_entrance() {
    let board = Board::new(4);
    let mut land = Batch::default();
    mill_common(&board, &mut land);
    let centre = vec2(-7200., 2800.);
    for offset in [vec2(-107., 13.), vec2(-80., -11.), vec2(-91., 39.)] {
        assert!(
            land.points.iter().any(|&[x, y, z]| {
                let p = vec2(x, z);
                (p * METRES - centre - offset).length() < 9.
                    && (y - board.surface(p)) * METRES > 1.4
            }),
            "no raised hedgerow at {offset}"
        );
    }
    for &[x, y, z] in &land.points {
        let p = vec2(x, z);
        let q = p * METRES - centre;
        if (-48. ..-39.).contains(&q.x) && (5. ..11.).contains(&q.y) {
            assert!(
                (y - board.surface(p)) * METRES < 0.3,
                "blocked cart track at {q}"
            );
        }
    }
}

#[test]
fn tithe_cart_and_picking_bays_have_different_reaches() {
    let board = Board::new(4);
    let site = vec2(-2800., 90.);
    let centre = roads::connection(board.map, site);
    let u = (roads::connection(board.map, site + Vec2::X * 50.) - centre).normalize();
    let mut geo = Geometry::default();
    orchard(&board, &mut geo, site);
    let mut extent = [0_f32; 2];
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        let h = (y - board.surface(p)) * board.scale;
        if (0.28..0.31).contains(&h) {
            let t = (p * METRES - centre).dot(u.perp());
            let i = usize::from(t > 0.);
            extent[i] = extent[i].max(t.abs());
        }
    }
    assert!(extent[0] - extent[1] > 17., "mirrored carts at {extent:?}");
}

#[test]
fn royal_quarter_has_shaded_walks_around_the_inner_junction() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    draw(&board, &mut geo);
    for p in [
        vec2(95., -44.),
        vec2(60., 102.),
        vec2(392., 390.),
        vec2(-118., 80.),
    ] {
        assert!(
            geo.land.points.iter().any(|&[x, y, z]| {
                vec2(x, z).distance(p / METRES) * METRES < 41.
                    && (y - board.surface(vec2(x, z))) * METRES > 4.
            }),
            "bare approach {p}"
        );
    }
}

mod landing;

#[test]
fn the_four_west_fort_walks_have_distinct_silhouettes() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    gardens(&board, &mut geo);
    let counts = [-141_f32, 11., 107., 164.].map(|angle| {
        let u = Vec2::from_angle(angle.to_radians());
        geo.land
            .points
            .iter()
            .filter(|&&[x, y, z]| {
                let p = vec2(x, z);
                let d = p * METRES - WEST;
                (70.0..=100.0).contains(&d.dot(u))
                    && d.dot(u.perp()).abs() < 5.
                    && (y - board.surface(p)) * METRES > 1.5
            })
            .count()
    });
    assert!(counts.iter().all(|&count| count > 0));
    assert_eq!(
        counts
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4,
        "repeated rows {counts:?}"
    );
}
