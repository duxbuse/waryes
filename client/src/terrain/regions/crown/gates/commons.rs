//! Walks and pocket gardens between the two exchanges.
use super::*;

fn shade(art: &mut Inlay<'_>, p: Vec2) {
    if !open(art.board, p, 6.) {
        return;
    }
    let key = pattern(p.as_ivec2());
    let ink = [0x65733f, 0x536937, 0x76783e, 0x445d38][key as usize % 4];
    art.board.plant_tree(
        art.land,
        p / METRES,
        (8. + byte(key, 1) * 4.) / METRES,
        (3.5 + byte(key, 2) * 1.4) / METRES,
        ink,
        Species::Oak,
    );
}

// Clipped corners and a limestone cap continue the trim of the pergola.
// The bench backs against the planter, leaving the path clear.
fn planter(art: &mut Inlay<'_>, tree: Vec2, u: Vec2, v: Vec2, seat: bool) {
    let at = |x: f32, y: f32| tree + u * x + v * y;
    let rim = [
        (-5., -3.),
        (5., -3.),
        (6.5, -1.5),
        (6.5, 1.5),
        (5., 3.),
        (-5., 3.),
        (-6.5, 1.5),
        (-6.5, -1.5),
        (-5., -3.),
    ];
    let lift = |p: Vec2, h: f32| point(p, art.board.surface(p / METRES) * METRES + h);
    for &[(x, y), (a, b)] in rim.array_windows() {
        let p = at(x, y);
        let q = at(a, b);
        art.quad([tree, p, q, tree], 0.57, 0x516737);
        for (h, w, d, ink) in [(0.3, 0.66, 0.94, ASHLAR), (0.84, 0.84, 0.27, CHALK)] {
            beam(art.land, lift(p, h), lift(q, h), w, d, ink);
        }
    }
    for x in [-4.4, 4.4] {
        let root = at(x, 0.);
        art.board.thicket(
            art.land,
            root / METRES,
            1.6 / METRES,
            pattern(root.as_ivec2()),
        );
    }
    if seat {
        for (z, h, w, d, ink) in [
            (-4.2, 0.42, 1.4, 1.03, SLATE),
            (-4.2, 1., 1.6, 0.32, 0x875436),
            (-3.65, 1.54, 0.32, 1.13, 0x75462d),
        ] {
            beam(
                art.land,
                lift(at(-2.6, z), h),
                lift(at(2.6, z), h),
                w,
                d,
                ink,
            );
        }
    }
}

fn walk(art: &mut Inlay<'_>, a: Vec2, b: Vec2, side: f32) {
    let u = (b - a).normalize();
    let v = u.perp() * side;
    art.strip(a, b, 7.8, 0.119, 0x746752);
    art.strip(a, b, 5.8, 0.124, 0xad9974);
    let count = (a.distance(b) / 21.).floor() as i32;
    for i in 0..count {
        let p = a.lerp(b, (i as f32 + 0.5) / count as f32);
        let key = pattern(p.as_ivec2());
        if key % 7 == 1 {
            continue;
        }
        let tree = p + v * 9.;
        if tree.distance(GARDENS[1].0) < 20. || !open(art.board, tree, 7.) {
            continue;
        }
        if tree.distance(GARDENS[1].0) < 82. {
            planter(art, tree, u, v, i % 2 == 0);
            shade(art, tree);
            continue;
        }
        art.strip(tree - u * 7., tree + u * 7., 8., 0.114, 0x53613a);
        shade(art, tree);
        if i % 4 == 2 {
            let q = tree - u * 5.;
            let seat = point(q, art.board.surface(q / METRES) * METRES + 0.48);
            industry::beam(
                art.land,
                seat - point(u, 0.) * 1.7,
                seat + point(u, 0.) * 1.7,
                1.1,
                1.,
                0x80543e,
            );
        }
    }
}

enum Garden {
    Oval,
    Square,
    Round,
}

fn court(art: &mut Inlay<'_>, site: Vec2, radius: f32, angle: f32, form: Garden) {
    let axis = Vec2::from_angle(angle);
    let ray = |i: i32| {
        let v = Vec2::from_angle(TAU * i as f32 / 24.);
        axis.rotate(match form {
            Garden::Round => v,
            Garden::Oval => v * vec2(1.15, 0.76),
            Garden::Square => v * (0.84 / v.abs().max_element()),
        })
    };
    for i in 0..24 {
        let a = ray(i);
        let b = ray(i + 1);
        for (r, t, ink) in [
            (0., 0.59, 0x51663e),
            (0.59, 0.68, 0x384f34),
            (0.68, 0.91, 0xb49d76),
            (0.91, 1., 0x766a52),
        ] {
            art.quad(
                [
                    site + a * r * radius,
                    site + b * r * radius,
                    site + b * t * radius,
                    site + a * t * radius,
                ],
                0.144,
                ink,
            );
        }
        if i % 6 == 3 {
            shade(art, site + a * radius * 1.21);
        }
        if i % 6 == 0 {
            if !matches!(form, Garden::Oval) || i % 12 == 0 {
                art.strip(site, site + a * radius, 3.7, 0.153, 0xb49d76);
            }
        } else if i % 2 == 0 {
            let p = site + a * radius * 0.52;
            if open(art.board, p, 2.5) {
                art.board
                    .thicket(art.land, p / METRES, 2. / METRES, pattern(p.as_ivec2()));
            }
        }
    }
}

pub(super) fn draw(board: &Board, land: &mut Batch) {
    let art = &mut Inlay { board, land };
    // Walks flank the station cutting. Branches serve the old parterres
    // in the angles between the two local roads and the royal avenue.
    for side in [-1., 1.] {
        let at = |z| vec2(side * 38., z);
        walk(art, at(24.), at(720.), -side);
        for z in [183., 273., 421., 557., 688.] {
            art.strip(at(z), vec2(side * 72., z), 5., 0.132, ASHLAR);
        }
    }
    for (x, z, u, v, side) in [
        (-854., -58., -86., -58., -1.),
        (-222., -10., -20., -10., 1.),
        (23., -17., 942., -17., 1.),
        (-649., 246., -40., -25., -1.),
        (-588., 260., -12., 4., 1.),
        (10., -51., 535., -284., -1.),
        (45., -27., 552., -253., 1.),
        (40., -56., 40., -166., 1.),
        (40., -116., 125., -116., -1.),
        (125., -116., 166., -92., -1.),
        (38., 145., 92., 145., 1.),
        (92., 145., 195., 219., 1.),
        (195., 219., 218., 238., 1.),
        (-38., 83., -132., 78., -1.),
        (-132., 78., -161., 48., 1.),
        (-482., 232., -414., 222., 1.),
        (-414., 222., -377., 150., 1.),
        (218., 238., 267., 293., 1.),
        (267., 293., 362., 367., 1.),
        (362., 367., 385., 445., -1.),
        (385., 445., 447., 520., 1.),
        (447., 520., 536., 590., 1.),
        (536., 590., 500., 668., -1.),
        (500., 668., 464., 680., -1.),
        (408., 286., 482., 328., -1.),
        (482., 328., 556., 360., -1.),
        (482., 328., 562., 413., 1.),
        (562., 413., 645., 453., 1.),
        (645., 453., 714., 464., 1.),
        (714., 464., 844., 266., 1.),
        (645., 453., 727., 558., -1.),
        (727., 558., 847., 693., 1.),
    ] {
        walk(art, vec2(x, z), vec2(u, v), side);
    }
    // A paved rest on the bend into the lower residential lane.
    let bend = vec2(500., 668.);
    for i in 0..12 {
        let ray = |j: i32| Vec2::from_angle(TAU * j as f32 / 12.);
        let (a, b) = (ray(i), ray(i + 1));
        art.quad([bend, bend + a * 11., bend + b * 11., bend], 0.137, ASHLAR);
        art.quad(
            [
                bend + a * 11.,
                bend + a * 12.,
                bend + b * 12.,
                bend + b * 11.,
            ],
            0.137,
            GRAVEL,
        );
    }
    for angle in [0.24_f32, 1.28] {
        let along = Vec2::from_angle(angle);
        let p = bend + along * 8.;
        let at = |x: f32, height: f32| {
            let q = p + along.perp() * x;
            point(q, board.surface(q / METRES) * METRES + height)
        };
        beam(art.land, at(-3., 0.52), at(3., 0.52), 1.45, 1.2, 0x775641);
        let back = point(along * 0.55, 0.);
        beam(
            art.land,
            at(-3., 1.65) + back,
            at(3., 1.65) + back,
            0.39,
            1.1,
            0x936643,
        );
    }
    shade(art, bend + vec2(12., 12.));
    use Garden::*;
    for (x, z, r, angle, form) in [
        (92., 145., 18., 0., Round),
        (125., -116., 22., 0., Square),
        (-132., 78., 22., 0., Oval),
        (-414., 222., 31., -0.18, Oval),
        (362., 367., 24., 0.78, Square),
        (482., 328., 26., 0.43, Oval),
        (645., 453., 30., 0.25, Round),
        (447., 520., 33., 0.73, Round),
        (727., 558., 36., 0.89, Square),
    ] {
        court(art, vec2(x, z), r, angle, form);
    }
}

#[test]
fn station_walk_keeps_the_parapet_clear_and_ends_in_a_seating_bay() {
    let board = Board::new(4);
    let mut land = Batch::default();
    draw(&board, &mut land);
    let mut rim = 0;
    let mut seats = 0;
    for &[x, y, z] in &land.points {
        let q = vec2(x, z);
        let p = q * METRES;
        let h = (y - board.surface(q)) * board.scale;
        if p.distance(vec2(102., 140.)) < 39. && (h - 0.144).abs() < 0.002 {
            assert!(
                p.distance(roads::project(p, BEACON, CITADEL)) > 26.,
                "bed crosses the parapet at {p}"
            );
            rim += 1;
        }
        if p.distance(vec2(500., 668.)) < 14. && h > 1. {
            seats += 1;
        }
    }
    assert!(
        rim > 24 && seats > 8,
        "missing garden or seating {rim}, {seats}"
    );
}

#[test]
fn pergola_walk_has_raised_tree_beds_and_a_bench_on_the_path_side() {
    let board = Board::new(4);
    let mut land = Batch::default();
    let a = vec2(92., 145.);
    let b = vec2(195., 219.);
    let u = (b - a).normalize();
    walk(
        &mut Inlay {
            board: &board,
            land: &mut land,
        },
        a,
        b,
        1.,
    );
    let mut rim = 0;
    let mut seat = 0;
    for &[x, y, z] in &land.points {
        let q = vec2(x, z);
        let d = (q * METRES - a).dot(u.perp());
        let h = (y - board.surface(q)) * METRES;
        if d > 11. && (0.52..1.3).contains(&h) {
            rim += 1;
        }
        if (4.0..5.8).contains(&d) && (1.35..2.5).contains(&h) {
            seat += 1;
        }
    }
    assert!(
        rim > 20 && seat > 4,
        "missing planter or seat: {rim}, {seat}"
    );
}
