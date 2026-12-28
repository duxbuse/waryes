//! Bleak Sound's cargo and ferry landings, in playable metres.
use super::*;
use water::METRES;

const ROOTS: [[f32; 2]; 4] = [
    [-850., -1000.],
    [1110., -1000.],
    [-1550., 3800.],
    [1720., 3400.],
];

#[test]
fn berths_overhang_open_water_and_leave_both_crossings_free() {
    let board = Board::new(3);
    let mut geo = Geometry::default();
    draw(&board, &mut geo);
    assert_eq!(geo.cranes.len(), 2);
    for &[x, z] in &ROOTS {
        assert!(board.shore(vec2(x, z) / METRES) > 0.);
        let tip = vec2(x - x.signum() * 227., z) / METRES;
        assert!(
            geo.land
                .points
                .iter()
                .any(|&p| Vec3::from(p).xz().distance(tip) < 28. / METRES)
        );
    }
    for crane in geo.cranes {
        for p in crane.landings {
            assert!(!board.map.ground(board.pos(p.xz())));
            assert!(crane.transit > p.y + crane.cargo.y);
        }
    }
    for &[_, _, z] in &geo.land.points {
        assert!((z * METRES + 800.).abs() > 80. && (z * METRES - 3600.).abs() > 80.);
    }
}

const IRON: u32 = 0x343f47;
const OCHRE: u32 = 0xe19839;
const SNOW: u32 = 0xc3d2d4;
const WOOD: u32 = 0x8a674c;

pub(super) fn draw(board: &Board, geo: &mut Geometry) {
    if board.id != 3 {
        return;
    }
    stores(board, geo);
    let u = METRES.recip();
    for [x, z] in ROOTS {
        let east = x > 0.;
        let cargo = z > 0.;
        let side = -x.signum();
        let p = |d: f32, y: f32, t: f32| vec3(x + side * d, y, z + side * t) * u;
        let land = &mut geo.land;
        // Steel stringers and timber decking run out to a transverse quay.
        let reach = if cargo { 190. } else { 146. };
        for (d, t, w, l, n) in [
            (reach * 0.5, 0., reach, 48., 36),
            (reach + 30., 0., 60., 210., 12),
        ] {
            land.block(p(d, 1., t), vec3(w, 5., l) * u, IRON);
            let step = w / n as f32;
            for i in 0..n {
                let at = d - w * 0.5 + (i as f32 + 0.5) * step;
                let shade = [0x97836a, 0xa18d76, 0x907f69, 0x91816f][i % 4];
                land.block(p(at, 3.5, t), vec3(step - 0.26, 1., l) * u, shade);
            }
        }
        for s in [-1., 1.] {
            for j in 1..=5 {
                let d = reach * j as f32 / 6.;
                land.block(p(d, -2., s * 23.), vec3(5., 14., 4.) * u, WOOD);
            }
            land.block(
                p(reach * 0.5, 4.3, s * 19.),
                vec3(reach, 0.6, 1.4) * u,
                SNOW,
            );
            for j in -4..=4 {
                let t = j as f32 * 24.;
                let d = reach + 30. + s * 29.;
                land.block(p(d, -2., t), vec3(4., 14., 6.) * u, IRON);
                land.block(p(d, 5.3, t), vec3(4.5, 1.3, 7.) * u, OCHRE);
            }
            let d = reach + 44.;
            let t = s * 97.;
            land.taper(p(d, 4., t), 2. * u, 1. * u, 21. * u, 6, IRON);
            land.block(p(d, 24., t), vec3(6., 2., 6.) * u, IRON);
            geo.fire.block(
                p(d, 26., t),
                vec3(5., 3., 5.) * u,
                if s > 0. { 0x79efb8 } else { 0xff7152 },
            );
        }

        // A low barge or passenger ferry lies alongside, with a raked bow.
        let ship = reach + 87.;
        let hull = if east { 0x275365 } else { 0x923d32 };
        let end = if cargo { 88. } else { 69. };
        let bow = |w: f32, y: f32, l: f32| {
            [
                (-w, -l),
                (-w, l - 20.),
                (-w * 0.52, l),
                (w * 0.52, l),
                (w, l - 20.),
                (w, -l),
            ]
            .map(|(a, t)| p(ship + a, y, t))
        };
        let mut boat = Batch::default();
        let bottom = bow(15., -6., end - 7.);
        let deck = bow(20., 3., end);
        for i in 0..6 {
            let j = (i + 1) % 6;
            boat.quad(bottom[i], bottom[j], deck[j], deck[i], hull);
            boat.tri(deck[i], deck[j], p(ship, 3., 0.), IRON);
        }
        // Bridge the fenders to the ferry entrance, leaving space for the
        // freight hoist along the centreline of the two outer berths.
        if !cargo {
            boat.block(p(ship - 20., 4., 0.), vec3(24., 2., 16.) * u, IRON);
            for t in [-8., 8.] {
                boat.block(p(ship - 20., 6., t), vec3(24., 2., 1.) * u, OCHRE);
            }
            for t in [-45., -30., -15., 15., 27.] {
                for s in [-1., 1.] {
                    boat.block(p(ship + 15.6 * s, 9., t), vec3(1., 3., 7.) * u, 0xffcb7a);
                }
            }
        }
        let cabin = if cargo { -end + 22. } else { -12. };
        let len = if cargo { 27. } else { 88. };
        boat.block(p(ship, 8., cabin), vec3(31., 10., len) * u, SNOW);
        boat.block(p(ship, 15., cabin), vec3(32., 4., len + 1.) * u, 0x243942);
        boat.block(p(ship, 18., cabin), vec3(34., 2., len + 3.) * u, SNOW);
        boat.block(
            p(ship, 23., cabin - len * 0.28),
            vec3(10., 12., 10.) * u,
            hull,
        );
        boat.block(
            p(ship, 29., cabin - len * 0.28),
            vec3(11., 3., 11.) * u,
            IRON,
        );
        boat.block(
            p(ship, 23., cabin + len * 0.28),
            vec3(22., 8., 11.) * u,
            SNOW,
        );
        boat.block(
            p(ship, 24., cabin + len * 0.28 + 5.6),
            vec3(17., 3., 1.) * u,
            0xffbf76,
        );
        if cargo {
            // The moving spreader runs transversely out over the hold.
            let bridge = reach + 51.;
            for t in [-16., 16.] {
                for d in [reach + 6., reach + 53.] {
                    land.block(p(d, 26., t), vec3(6., 44., 5.) * u, OCHRE);
                }
                land.block(p(bridge, 49., t), vec3(126., 6., 5.) * u, OCHRE);
                land.block(p(bridge, 52., t), vec3(124., 1., 3.) * u, IRON);
                geo.fire
                    .block(p(bridge + 62., 53., t), vec3(2., 2., 4.) * u, 0xff6845);
            }
            for d in [bridge - 60., bridge + 60.] {
                land.block(p(d, 47., 0.), vec3(5., 6., 35.) * u, IRON);
            }
            land.block(p(bridge - 46., 50., 0.), vec3(18., 13., 22.) * u, 0x995235);
            geo.cranes.push(cranes::Crane {
                landings: [p(reach + 29., 4., 0.), p(ship, 3., 0.)],
                rail: 52.5 * u,
                transit: 26. * u,
                cargo: vec3(26., 6., 9.) * u,
                trolley: vec3(40., 7., 10.) * u,
            });
        }
        // West Pier handles strapped timber. The other docks handle containers.
        for (d, h, rows) in [(reach + 26., 4., 4), (ship, 3., if cargo { 2 } else { 0 })] {
            let land = if d == ship { &mut boat } else { &mut *land };
            for j in 0..rows {
                let t = [40., -36., 76., -75.][j];
                for k in -1i32..=1 {
                    let a = d + k as f32 * 10.;
                    let high = if k == 0 { 12. } else { 6. };
                    if cargo && !east {
                        land.block(p(a, h + high * 0.5, t), vec3(9., high, 29.) * u, WOOD);
                        for row in [-3., 0., 3.] {
                            land.block(p(a + row, h + high, t), vec3(2.6, 2., 29.) * u, 0xc89865);
                        }
                        for b in [-9., 9.] {
                            land.block(p(a, h + high + 1., t + b), vec3(9., 0.8, 1.5) * u, IRON);
                        }
                    } else {
                        let ink =
                            [0x418077, 0xa1513a, 0xb58243, 0x586877][((k + 1) as usize + j) % 4];
                        land.block(p(a, h + high * 0.5, t), vec3(9., high, 28.) * u, ink);
                        land.block(p(a, h + high, t), vec3(8., 1., 27.) * u, tint(ink, 1.25));
                    }
                }
            }
        }
        provinces::moor(geo, boat, p(ship, 0., 0.));
    }
}

// The receiving yards sit on the landward end of the two cargo berths.
// Keep the long stock rows below the level of the infantry roofs.
fn stores(board: &Board, geo: &mut Geometry) {
    let u = METRES.recip();
    for (origin, columns, rows) in [
        (vec2(1987., 3433.), 8, 6),
        (vec2(2331., 3704.), 6, 5),
        (vec2(2748., 3791.), 9, 2),
        (vec2(-1998., 3428.), 10, 4),
        (vec2(-2302., 3724.), 5, 5),
        (vec2(-2740., 3420.), 8, 2),
    ] {
        let timber = origin.x < 0.;
        let left = origin.x.signum();
        for i in 0..columns {
            for row in 0..rows {
                let seed = woods::pattern(origin.as_ivec2() + ivec2(i, row));
                if woods::byte(seed, 1) < 0.17 {
                    continue;
                }
                let centre = origin + vec2(left * i as f32 * 15., row as f32 * 7.5);
                let p = centre * u;
                let pos = p * board.scale;
                if board.map.structure_at(pos.into()).is_some()
                    || near_lane(board.map, pos, true, 14.)
                    || near_lane(board.map, pos, false, 14.)
                    || board.rail_intersects(Rect::from_center_size(pos, Vec2::splat(31.)), 0.)
                {
                    continue;
                }
                let base = point(p, board.surface(p) + 0.2 * u);
                if timber {
                    for j in -1..=1 {
                        geo.land.block(
                            base + vec3(0., 0.85, j as f32 * 1.86) * u,
                            vec3(13., 1.7, 1.67) * u,
                            if j == 0 { WOOD } else { 0xb28456 },
                        );
                    }
                    for x in [-3.9, 3.9] {
                        geo.land.block(
                            base + vec3(x, 1.75, 0.) * u,
                            vec3(0.45, 0.18, 5.5) * u,
                            IRON,
                        );
                    }
                } else {
                    let h = if seed.is_multiple_of(3) { 2.7 } else { 4.3 };
                    let ink = [0xa34732, 0x366979, 0x526456, 0xe0a953, 0x914b3a][seed as usize % 5];
                    geo.land
                        .block(base + Vec3::Y * (h * 0.5 * u), vec3(13., h, 5.7) * u, ink);
                    geo.land.block(
                        base + Vec3::Y * h * u,
                        vec3(12.4, 0.19, 5.1) * u,
                        mix(ink, SNOW, woods::byte(seed, 3) * 0.53),
                    );
                }
            }
        }
    }
}
