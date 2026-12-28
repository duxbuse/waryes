//! Marlfield's co-operative grain elevator and the wagon scale at its gate.
use super::*;

pub(super) fn serves(board: &Board, site: &maps::Building) -> bool {
    board.id == 0 && site.name == "Marlfield"
}

// The four bins and the tall handling house share one surveyed plinth.
// Local model units match the other district landmarks.
pub(super) fn model(land: &mut Batch, lights: &mut Batch) {
    let red = 0x98452d;
    let cream = 0xdebf84;
    let steel = 0x416265;
    for x in [-0.04, 0.87] {
        for z in [-0.5, 0.5] {
            let bin = |h| vec3(x, h, z);
            land.taper(bin(0.), 0.426, 0.426, 0.97, 16, 0xbfae88);
            for y in [0.12, 0.42, 0.73, 0.94] {
                land.taper(bin(y), 0.436, 0.436, 0.032, 16, 0x82796a);
            }
            land.taper(bin(0.97), 0.45, 0.10, 0.255, 16, steel);
            land.taper(bin(1.22), 0.115, 0.115, 0.075, 10, 0xc79957);
            land.taper(bin(1.295), 0.095, 0.076, 0.045, 10, IRON);
            // Standing seams radiate out from the inspection hatch.
            for n in 0..8 {
                let v = Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_4);
                let r = point(v, 0.);
                let d = point(v.perp(), 0.) * 0.009;
                let a = bin(1.238) + r * 0.11;
                let b = bin(0.985) + r * 0.448;
                land.quad(a - d, a + d, b + d, b - d, 0x779084);
            }
        }
    }
    // Red weatherboards, a high row of lit vents and a slate gable.
    let wall = |h| vec3(-0.93, h, 0.);
    land.block(wall(0.66), vec3(0.83, 1.32, 1.85), red);
    for h in [0.17, 0.86, 1.22] {
        land.block(wall(h), vec3(0.866, 0.068, 1.9), cream);
    }
    for s in [-1., 1.] {
        let at = |x, y| vec3(x, y, s * 0.965);
        for x in [-1.2, -0.93, -0.66] {
            lights.block(at(x, 1.04), vec3(0.14, 0.156, 0.084), LIGHT);
        }
        land.block(at(-0.93, 0.37), vec3(0.54, 0.74, 0.09), IRON);
        land.block(at(-0.93, 0.75), vec3(0.75, 0.063, 0.245), steel);
        let a = at(-1.39, 1.31);
        let b = at(-0.47, 1.31);
        let c = at(-0.93, 1.61);
        if s > 0. {
            land.tri(a, b, c, cream);
        } else {
            land.tri(b, a, c, cream);
        }
        let far = Vec3::Z * (s * 1.93);
        let edge = if s > 0. { b } else { a };
        land.quad(edge, edge - far, c - far, c, 0x4e5353);
    }
    land.block(wall(1.615), vec3(0.082, 0.067, 1.99), 0xc27b48);
    // The enclosed grain conveyor feeds both pairs through a common spine.
    land.block(vec3(0.33, 1.16, 0.), vec3(1.77, 0.16, 0.19), 0x753928);
    land.block(vec3(0.33, 1.255, 0.), vec3(1.77, 0.055, 0.235), 0xc98447);
    for x in [-0.04, 0.87] {
        land.block(vec3(x, 1.245, 0.), vec3(0.126, 0.11, 0.92), 0xd9b272);
        land.block(vec3(x, 1.32, 0.), vec3(0.24, 0.11, 0.24), 0x814330);
    }
}

// A gridded wagon scale lies on the intake road from the north store.
// The yard continues to the cottages in the west and the market to the south.
pub(super) fn yard(board: &Board, geo: &mut Geometry, centre: Vec2, cell: Vec2) {
    let u = board.scale.recip();
    let half = cell * (board.scale * 0.5);
    let at = |x, z| centre + vec2(x, z) * u;
    let stone = &mut geo.land;
    let rim = [
        (-61., -22.),
        (-34., -45.),
        (24., -45.),
        (50., -29.),
        (60., 4.),
        (46., 39.),
        (-24., 45.),
        (-53., 27.),
        (-61., -22.),
    ];
    for &[(x, z), (l, r)] in rim.array_windows() {
        let a = at(x, z);
        let b = at(l, r);
        board.drape(stone, [centre, a, b, centre], 0.68, 0x927e67);
        board.drape(
            stone,
            [a, b, b.lerp(centre, 0.095), a.lerp(centre, 0.095)],
            0.72,
            0x806d57,
        );
    }
    // Ruts fan out into the turning court. Keep all service roads on grade.
    let mut approach = |stations: &[(Vec2, f32)]| {
        let last = stations.len() - 1;
        let edge = |i: usize| {
            let d = stations[(i + 1).min(last)].0 - stations[i.saturating_sub(1)].0;
            d.normalize().perp() * u
        };
        for i in 0..last {
            let strip = |land: &mut Batch, offset: f32, w: f32, v: f32, h, ink| {
                let a = stations[i].0 + edge(i) * offset;
                let b = stations[i + 1].0 + edge(i + 1) * offset;
                let l = edge(i) * w;
                let r = edge(i + 1) * v;
                board.drape(land, [a - l, a + l, b + r, b - r], h, ink);
            };
            strip(stone, 0., stations[i].1, stations[i + 1].1, 0.735, 0x9d876c);
            let width = |j: usize| {
                if j == 0 || j == last {
                    0.07
                } else if j == 1 || j == last - 1 {
                    0.47
                } else {
                    0.71
                }
            };
            for s in [-2.75, 2.75] {
                strip(stone, s, width(i), width(i + 1), 0.76, 0x756552);
            }
        }
    };
    approach(&[
        (at(-9., -18.), 12.),
        (at(-9., -32.), 11.),
        (at(-9., -47.), 10.),
        (at(-8., -54.), 9.),
        (at(-7., -half.y + 6.), 8.),
    ]);
    approach(&[
        (at(-21., 0.), 12.),
        (at(-34., 2.), 12.),
        (at(-49., 3.), 11.),
        (at(-66., 1.), 10.),
        (at(-half.x + 6., 0.), 8.),
    ]);
    approach(&[
        (at(22., 21.), 12.),
        (at(21., 32.), 12.),
        (at(20., 42.), 11.),
        (at(21., 53.), 10.),
        (at(23., half.y - 5.), 9.),
    ]);
    // Swing past the last pair of trees, then follow the field margin
    // to the flared mouth of the allotment track.
    let east = half.x - 5.;
    approach(&[
        (at(23., 1.), 12.),
        (at(43., -2.), 12.),
        (at(62., -3.), 10.),
        (at(75., 0.), 7.),
        (at(east - 3., 8.), 5.),
        (at(east, 17.), 4.4),
        (at(east, 31.), 4.2),
        (at(east + 1., 40.), 4.1),
        (at(east + 6., 45.), 4.2),
        (at(east + 10., 46.), 4.),
    ]);
    let mut slab = |x, z, w, d, h, ink| board.slab_at(stone, at(x, z), vec2(w, d) * u, h, ink);
    slab(-9., -35., 17., 28., 0.82, 0x554d47);
    slab(-9., -35., 13., 25., 0.89, 0x74716a);
    for i in 0..11 {
        slab(-9., -46. + i as f32 * 2.2, 10., 0.57, 0.95, 0x413934);
    }
    for side in [-1., 1.] {
        slab(-9. + side * 6., -35., 1.1, 25., 0.97, 0xe2b263);
        slab(21., -29. + side * 8., 33., 0.97, 0.87, 0xd8be83);
    }
    slab(-18., 26., 48., 19., 0.81, 0x6f6055);
    for i in 0..3 {
        slab(-30. + i as f32 * 14., 26., 10., 15., 0.84, 0x96775c);
    }
    // Pallets of grain sacks alongside the open loading face.
    for i in [0, 2] {
        for j in 0..3 {
            let q = at(-30. + i as f32 * 14., 21. + j as f32 * 4.7);
            let base = point(q, board.surface(q));
            stone.block(base + Vec3::Y * 1.45 * u, vec3(8., 1.4, 4.) * u, 0x745137);
            for k in 0..2 {
                let p = base + vec3(-1.96 + 3.92 * k as f32, 2., 0.) * u;
                stone.taper(
                    p,
                    2.05 * u,
                    1.74 * u,
                    (2.35 + 0.46 * ((i + j + k) % 3) as f32) * u,
                    7,
                    0xc8ab72,
                );
            }
        }
    }
    board.hay_cart(stone, at(21., -28.), Vec2::X);
    board.parked(stone, at(-16., 26.), false, true, 19);
    board.parked(stone, at(43., 17.), true, false, 9);
    for side in [-1., 1.] {
        let z = side * 51.;
        board.wall(&mut geo.land, at(-55., z), at(-23., z));
        board.wall(&mut geo.land, at(38., z), at(60., z));
        for x in [-22., 37.] {
            board.lamp(geo, at(x, z));
        }
    }
}

#[test]
fn marlfield_tracks_curve_out_to_the_east_allotment_gate() {
    let board = Board::new(0);
    let id = board
        .map
        .buildings
        .iter()
        .position(|site| serves(&board, site))
        .unwrap();
    let layout = board.layout(id);
    let block = layout.blocks.iter().find(|b| b.kind == b'+').unwrap();
    let mut geo = Geometry::default();
    yard(&board, &mut geo, block.centre, block.size);
    let mut ruts = Vec::new();
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        let q = (p - block.centre) * board.scale;
        if q.x > 44. && ((y - board.surface(p)) * board.scale - 0.76).abs() < 0.007 {
            ruts.push(q);
        }
    }
    let gate = vec2(block.size.x * board.scale * 0.5 - 3., 44.);
    assert!(
        ruts.iter().any(|q| q.distance(gate) < 6.),
        "missing turn at {gate:?}, ruts {ruts:?}"
    );
    assert!(
        ruts.iter()
            .any(|q| (13.0..28.).contains(&q.y) && q.x > gate.x - 7.)
    );
}
