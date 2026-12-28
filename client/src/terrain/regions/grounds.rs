//! Public spaces between the landmark footprints, tied into the through roads.
//! Keep the centre of each objective free for vehicles.
use super::*;

pub(super) fn draw(art: &mut Inlay<'_>) {
    match art.board.id {
        0 => abbey_and_jetty(art),
        1 => old_town(art),
        2 => mines(art),
        3 => ports(art),
        4 => baileys(art),
        _ => unreachable!(),
    }
}

fn forecourt(art: &mut Inlay<'_>, p: Vec2, size: Vec2, colour: u32) {
    art.rect(p, size, 0.123, tint(colour, 0.71));
    art.rect(p, size - 6., 0.135, colour);
    for sign in [-1., 1.] {
        art.rect(
            p + vec2(0., sign * (size.y / 2. - 6.)),
            vec2(size.x - 12., 1.8),
            0.147,
            tint(colour, 1.27),
        );
    }
}

fn drive(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, ink: u32) {
    art.strip(a, b, width + 4., 0.174, tint(ink, 0.68));
    art.strip(a, b, width, 0.182, ink);
    let side = (b - a).normalize().perp() * (width * 0.33);
    for offset in [-side, side] {
        art.strip(a + offset, b + offset, 1.7, 0.194, tint(ink, 0.83));
    }
}

fn abbey_and_jetty(art: &mut Inlay<'_>) {
    forecourt(art, vec2(-391., -155.), vec2(115., 225.), 0x9c9079);
    drive(art, vec2(-325., -255.), vec2(-325., 0.), 16., 0xafa387);
    drive(art, vec2(-403., -36.), vec2(-18., -36.), 11., 0xae9778);
    drive(art, vec2(0., 65.), vec2(183., 65.), 12., 0xa69277);
    for s in [-1., 1.] {
        forecourt(
            art,
            vec2(s * 155., 5200. + s * 104.),
            vec2(269., 174.),
            0x978980,
        );
        forecourt(
            art,
            vec2(s * 430., 5200. - s * 88.),
            vec2(238., 130.),
            0x887a6a,
        );
        drive(
            art,
            vec2(0., 5200. + s * 35.),
            vec2(s * 744., 5200. + s * 35.),
            17.,
            0x71685b,
        );
        for x in [32., 305., 540., 758.] {
            drive(
                art,
                vec2(s * x, 5200. - s * 112.),
                vec2(s * x, 5200. + s * 126.),
                14.,
                0x756959,
            );
        }
    }
    drive(art, vec2(-183., -5253.), vec2(0., -5253.), 12., 0x7b7a6c);
}

fn old_town(art: &mut Inlay<'_>) {
    forecourt(art, vec2(-192., -311.), vec2(358., 321.), 0xa69a82);
    forecourt(art, vec2(196., -254.), vec2(274., 250.), 0x9c907d);
    for sign in [-1., 1.] {
        drive(
            art,
            vec2(sign * 359., -116.),
            vec2(sign * 359., 0.),
            13.,
            0x807364,
        );
        drive(
            art,
            vec2(sign * 38., -600.),
            vec2(sign * 38., -98.),
            19.,
            0x827669,
        );
        drive(
            art,
            vec2(sign * 600., -484.),
            vec2(sign * 38., -484.),
            20.,
            0x807364,
        );
        drive(
            art,
            vec2(sign * 359., -116.),
            vec2(sign * 38., -116.),
            15.,
            0x907e69,
        );
        drive(
            art,
            vec2(sign * 359., -390.),
            vec2(sign * 359., -116.),
            13.,
            0x807364,
        );
        drive(
            art,
            vec2(sign * 300., 8000.),
            vec2(sign * 300., 8170.),
            25.,
            0x6b6560,
        );
    }
    forecourt(art, vec2(-11., 4787.), vec2(564., 239.), 0xaa8967);
    forecourt(art, vec2(-165., 4944.), vec2(298., 189.), 0x8f795e);
    for z in [4640., 4766., 4863.] {
        drive(art, vec2(-331., z), vec2(300., z), 14., 0x846d56);
    }
    drive(art, vec2(-323., 4640.), vec2(-323., 4980.), 17., 0x816c59);
    drive(art, vec2(292., 4640.), vec2(292., 4800.), 17., 0x816c59);
}

fn mines(art: &mut Inlay<'_>) {
    for sign in [-1., 1.] {
        let x = if sign > 0. { -175. } else { 39. };
        let z = sign * 6498.;
        drive(art, vec2(x - 300., z), vec2(x + 300., z), 18., 0x986746);
        for dx in [-212., 46., 192.] {
            let end = vec2(x + dx, z + sign * 94.);
            drive(art, vec2(x + dx - 39., z), end, 14., 0xa17c5c);
        }
        drive(
            art,
            vec2(-3650. * sign, 3200. * sign),
            vec2(-3650. * sign, 3100. * sign),
            18.,
            0x7e5947,
        );
    }
}

// Wheel polish thins as traffic fans out to turn or park. The wear
// ends inside the pavement, before the kerb fillets and stop lines.
fn port_wear(art: &mut Inlay<'_>, a: Vec2, b: Vec2, half: f32, ink: u32) {
    let axis = (b - a).normalize();
    let side = axis.perp();
    let fade = (a.distance(b) * 0.38).min(19.);
    for sign in [-1., 1.] {
        let shift = side * sign * half * 0.66;
        let at = |p: Vec2, w: f32| [p + shift - side * w, p + shift + side * w];
        let [start, end] = [a + axis * fade, b - axis * fade];
        art.strip(start + shift, end + shift, 1.7, 0.194, tint(ink, 0.83));
        for (from, to) in [(a, start), (b, end)] {
            let mut edge = at(from, 0.08);
            for i in 1..=5 {
                let t = i as f32 / 5.;
                let next = at(from.lerp(to, t), 0.08 + 0.77 * t);
                art.quad(
                    [edge[0], edge[1], next[1], next[0]],
                    0.194,
                    tint(ink, 1. - 0.17 * t),
                );
                edge = next;
            }
        }
    }
}

// A rounded parking head closes the end of a cross drive. Only the
// two approaches connected to a shore road continue past the apron.
fn parking_head(art: &mut Inlay<'_>, p: Vec2, dir: f32, half: f32, ink: u32) {
    let radial = |i: usize| {
        let theta = i as f32 * std::f32::consts::PI / 14.;
        vec2(theta.cos(), dir * theta.sin())
    };
    for i in 0..14 {
        let [a, b] = [radial(i), radial(i + 1)];
        art.quad([p, p + a * half, p + b * half, p], 0.182, ink);
        art.quad(
            [
                p + a * half,
                p + a * (half + 2.),
                p + b * (half + 2.),
                p + b * half,
            ],
            0.174,
            tint(ink, 0.68),
        );
    }
    // Worn parking limit just inside the radius.
    art.rect(
        p + Vec2::Y * dir * 3.,
        vec2(half * 1.25, 0.87),
        0.202,
        0xad955f,
    );
}

fn ports(art: &mut Inlay<'_>) {
    for sign in [-1., 1.] {
        for side in [-1., 1.] {
            forecourt(
                art,
                vec2(sign * 1870., -800. + side * 97.),
                vec2(633., 158.),
                0x73777b,
            );
            forecourt(
                art,
                vec2(sign * 2450., 3600. + side * 125.),
                vec2(968., 178.),
                0x6c6e70,
            );
        }
        for (z, xs, half, extent, ink) in [
            (-800., &[1540., 1850., 2180.][..], 8.5, 140., 0x616267),
            (
                3600.,
                &[1920., 2220., 2670., 2960.][..],
                9.5,
                180.,
                0x5b5c61,
            ),
        ] {
            let first = xs[0];
            let last = xs[xs.len() - 1];
            for side in [-1., 1.] {
                let at = |x| vec2(x * sign, z + side * 60.);
                art.strip(at(first), at(last), 23., 0.174, tint(0x575961, 0.68));
                art.strip(at(first), at(last), 19., 0.182, 0x575961);
                for &[left, right] in xs.array_windows() {
                    port_wear(
                        art,
                        at(left + half + 4.),
                        at(right - half - 4.),
                        9.5,
                        0x575961,
                    );
                    let run = right - left - 64.;
                    let count = (run / 68.).ceil() as usize;
                    for i in 0..count {
                        let x = left + 32. + (i as f32 + 0.5) * run / count as f32;
                        art.strip(at(x - 10.), at(x + 10.), 1.25, 0.205, 0xd6a455);
                    }
                }
            }
            for &x in xs {
                let axis = |d| vec2(x * sign, z + d);
                let ends = [-1., 1.].map(|dir| {
                    let through = x == first && if z < 0. { dir < 0. } else { dir * sign < 0. };
                    let p = axis(dir * if through { extent } else { extent - half - 2. });
                    if !through {
                        parking_head(art, p, dir, half, ink);
                    }
                    p
                });
                let [a, b] = ends;
                art.strip(a, b, 2. * half + 4., 0.174, tint(ink, 0.68));
                art.strip(a, b, 2. * half, 0.182, ink);
                port_wear(art, a, axis(-72.), half, ink);
                port_wear(art, axis(-48.), axis(48.), half, ink);
                port_wear(art, axis(72.), b, half, ink);
                for side in [-1., 1.] {
                    let p = vec2(x * sign, z + side * 60.);
                    art.rect(p, vec2(half * 2. + 0.1, 23.1), 0.196, 0x60616a);
                    art.rect(p, vec2(half * 2. + 4., 19.1), 0.197, 0x60616a);
                    for dx in [-1., 1.] {
                        if (x == first && dx == -sign) || (x == last && dx == sign) {
                            // No fourth arm here. Roll the outside kerb into
                            // a shallow shoulder, flush with the cross drive.
                            let rim = |i: usize, offset: f32| {
                                let t = i as f32 / 12.;
                                let lip = 3.4 * blend(1. - (2. * t - 1.).abs());
                                p + vec2(dx * (half + lip + offset), 35. * (t - 0.5))
                            };
                            for i in 0..12 {
                                let a = rim(i, 0.);
                                let b = rim(i + 1, 0.);
                                art.quad([a, b, vec2(p.x, b.y), vec2(p.x, a.y)], 0.198, 0x60616a);
                                art.quad([a, rim(i, 2.), rim(i + 1, 2.), b], 0.201, 0x484c54);
                            }
                            art.rect(
                                p + vec2(-dx * (half + 12.), 4.7 * dx),
                                vec2(1.55, 7.6),
                                0.205,
                                0xd6a455,
                            );
                            continue;
                        }
                        // Keep the existing quarter-circle returns on open arms.
                        for dz in [-1., 1.] {
                            let at = |a: f32, b: f32| p + vec2(dx * a, dz * b);
                            let corner = at(half, 9.5);
                            let arc = |i: i32, r: f32| {
                                let a = i as f32 * std::f32::consts::FRAC_PI_2 / 6.;
                                at(half + 8. - r * a.cos(), 17.5 - r * a.sin())
                            };
                            for j in 0..6 {
                                art.quad(
                                    [corner, arc(j, 8.), arc(j + 1, 8.), corner],
                                    0.198,
                                    0x60616a,
                                );
                                art.quad(
                                    [arc(j, 8.), arc(j, 6.4), arc(j + 1, 6.4), arc(j + 1, 8.)],
                                    0.201,
                                    0x484c54,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // Shore access to the four quay heads.
    for (x, z, end) in [
        (-850., -1000., -1540.),
        (1110., -1000., 1540.),
        (-1550., 3800., -1920.),
        (1720., 3400., 1920.),
    ] {
        drive(art, vec2(x, z), vec2(end, z), 22., 0x726d64);
        drive(
            art,
            vec2(end, z),
            vec2(
                end,
                if z < 0. {
                    -940.
                } else if z < 3600. {
                    3420.
                } else {
                    3780.
                },
            ),
            if z < 0. { 17. } else { 19. },
            0x726d64,
        );
    }
}

fn baileys(art: &mut Inlay<'_>) {
    for (p, size, gate) in [
        (vec2(1241., 742.), vec2(262., 290.), vec2(1218., 822.)),
        (vec2(-1258., -789.), vec2(315., 201.), vec2(-1330., -838.)),
        (vec2(-3610., -230.), vec2(212., 194.), vec2(-3563., -186.)),
        (vec2(3600., 218.), vec2(250., 194.), vec2(3540., 170.)),
    ] {
        forecourt(art, p, size, 0x938772);
        let end = if p.x.abs() > 3000. {
            vec2(p.x, 0.)
        } else {
            vec2(1200. * p.x.signum(), 1000. * p.y.signum())
        };
        drive(art, gate, end, 24., 0xb39b74);
        for sign in [-1., 1.] {
            let q = p + vec2(sign * (size.x * 0.5 - 40.), 0.);
            let d = vec2(0., size.y * 0.37);
            art.strip(q - d, q + d, 9., 0.187, 0xbaab8e);
        }
    }
}

#[test]
fn the_market_yard_covers_the_last_crop_rows() {
    let board = Board::new(maps::airfield::BOARD);
    let mut geo = Geometry::default();
    board.terraces(&mut geo);
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        let [x, z] = (p * METRES).to_array();
        if (-310. ..-25.).contains(&x) && (4855. ..5020.).contains(&z) {
            assert!(
                (y - board.surface(p)) * board.scale < 0.123,
                "crop above the yard at {x} {z}"
            );
        }
    }
}

#[test]
fn ferry_access_has_rounded_flush_crossings_above_the_side_strips() {
    let board = Board::new(3);
    let mut land = Batch::default();
    ports(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for z in [-740., -860.] {
        let centre = vec2(-2180., z);
        let mut arcs = [0; 4];
        for &v in &land.points {
            let p = Vec3::from(v);
            let delta = p.xz() * METRES - centre;
            let height = (p.y - board.surface(p.xz())) * board.scale;
            if delta.abs().min_element() > 8.
                && delta.abs().max_element() < 20.
                && height > 0.195
                && height < 0.203
            {
                arcs[usize::from(delta.x > 0.) + 2 * usize::from(delta.y > 0.)] += 1;
            }
        }
        assert!(
            arcs.iter().all(|&n| n >= 4),
            "missing turning arcs {arcs:?}"
        );
    }
}

#[test]
fn port_service_lanes_stop_inside_the_terminal_kerbs() {
    let board = Board::new(3);
    let mut land = Batch::default();
    ports(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for (z, start, end) in [(-800., 1540., 2180.), (3600., 1920., 2960.)] {
        for (x, dir) in [(start, -1.), (end, 1.)] {
            for side in [-1., 1.] {
                let mut bars = [false; 2];
                for &v in &land.points {
                    let p = Vec3::from(v);
                    let delta = p.xz().abs().x * METRES - x;
                    let d = delta * dir;
                    let dz = (p.z * METRES - z - side * 60.).abs();
                    if dz > 10. || d.abs() > 50. {
                        continue;
                    }
                    let height = (p.y - board.surface(p.xz())) * board.scale;
                    if (height - 0.205).abs() < 0.0008 {
                        assert!(d < -16., "paint through outer junction at {x} {z}: {d}");
                        bars[usize::from(p.x > 0.)] = true;
                    }
                    if (height - 0.194).abs() < 0.0008 {
                        assert!(d < 12., "rut beyond the outer kerb at {x} {z}: {d}");
                    }
                }
                assert!(bars.into_iter().all(|present| present));
            }
        }
    }
}
