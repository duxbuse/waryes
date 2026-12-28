//! Altar Lake's fishing jetty, split beyond the launch shed.
use super::*;

fn shore(board: &Board) -> Vec2 {
    let (mut dry, mut wet) = (vec2(3500., 4900.), vec2(3500., 5000.));
    for _ in 0..10 {
        let p = (dry + wet) * 0.5;
        if board.shore(p / METRES) > 0. {
            dry = p;
        } else {
            wet = p;
        }
    }
    dry
}

// Both scales use the same fork and unequal arms. Only the casing grows
// when the timber deck becomes less than two pixels wide.
pub(super) fn draw(board: &Board, land: &mut Batch, pixel: Option<f32>) {
    let foot = shore(board);
    let head = foot + vec2(0., 149.);
    let west = foot + vec2(-168., 277.);
    let east = foot + vec2(111., 234.);
    let ink = 0x362d2b;
    let capping = 0xe4c088;
    for (from, to, w) in [
        (foot - Vec2::Y * 32., head, 39.),
        (head, west, 32.),
        (head, east, 28.),
    ] {
        let u = (to - from).normalize();
        let side = u.perp();
        let at = point;
        let p = from - u * 6.;
        let q = to + u * 6.;
        if let Some(pixel) = pixel {
            let edge = pixel.clamp(7., 22.);
            beam(land, at(p, 7.), at(q, 7.), w + 1.9 * edge, 0.6, ink);
            beam(land, at(p, 8.), at(q, 8.), w + 0.52 * edge, 0.6, capping);
            continue;
        }
        beam(land, at(p, 1.), at(q, 1.), w, 4.5, 0x58493f);
        let n = (p.distance(q) / 4.).round() as usize;
        for i in 0..n {
            let plank = p.lerp(q, (i as f32 + 0.5) / n as f32);
            let d = side * w * 0.5;
            let colour = if i % 3 == 0 { 0xb18c64 } else { 0x98704b };
            beam(
                land,
                at(plank - d, 3.5),
                at(plank + d, 3.5),
                p.distance(q) / n as f32 - 0.14,
                0.8,
                colour,
            );
        }
        for s in [-1., 1.] {
            let d = side * (w * 0.5 - 1.) * s;
            beam(land, at(p + d, 4.), at(q + d, 4.), 1.8, 1.3, capping);
            for i in 0..=6 {
                let pile = from.lerp(to, i as f32 / 6.) + d;
                land.taper(
                    point(pile, -16.) / METRES,
                    2.5 / METRES,
                    2. / METRES,
                    23. / METRES,
                    8,
                    ink,
                );
                land.taper(
                    point(pile, 7.) / METRES,
                    2.3 / METRES,
                    2.3 / METRES,
                    1. / METRES,
                    8,
                    CHALK,
                );
            }
        }
    }
    // The red launch shed opens onto the western float.
    let bay = foot + vec2(-40., 73.);
    let block = |land: &mut Batch, h, w, d, y, colour| {
        land.block(point(bay, h) / METRES, vec3(w, y, d) / METRES, colour);
    };
    if pixel.is_some() {
        block(land, 9., 65., 96., 0.35, ink);
        block(land, 10., 45., 73., 0.35, 0xe48a50);
        return;
    }
    block(land, 0., 57., 93., 7.9, SLATE);
    block(land, 13., 39., 68., 19., 0x93472f);
    block(land, 22., 43., 72., 2., CHALK);
    block(land, 24., 44., 73., 2., 0xaa5035);
    block(land, 26., 33., 73., 2., 0xbf6444);
    block(land, 28., 15., 73., 2., 0xc78153);
    for s in [-1., 1.] {
        let at = |x, z: f32, y| point(bay + vec2(x, z * s), y) / METRES;
        land.block(at(0., 34., 11.), vec3(27., 15., 1.) / METRES, ink);
        for x in [-15., 15.] {
            land.block(at(x, 34., 12.), vec3(2., 18., 2.) / METRES, CHALK);
        }
        for i in -2..=2 {
            land.block(
                at(i as f32 * 11., 42., 4.),
                vec3(3., 4., 3.) / METRES,
                capping,
            );
        }
    }
}

#[test]
fn altar_lake_has_one_short_split_landing_on_the_north_bank() {
    let board = Board::new(4);
    let foot = shore(&board);
    assert!(board.shore(foot / METRES).abs() * METRES < 0.25);
    assert!(board.distance_to_road(foot / METRES) * METRES > 90.);
    for scale in [None, Some(18.)] {
        let mut land = Batch::default();
        if let Some(pixel) = scale {
            board.capital_chart(&mut land, pixel);
        } else {
            draw(&board, &mut land, None);
        }
        for arm in [vec2(-168., 277.), vec2(111., 234.)] {
            let end = foot + arm;
            assert!(board.shore(end / METRES) * METRES < -65.);
            assert!(
                land.points
                    .iter()
                    .any(|&p| (Vec3::from(p).xz() * METRES).distance(end) < 33.),
                "missing float at {end}"
            );
        }
    }
}
