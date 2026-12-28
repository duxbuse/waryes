//! Storage strips along the outer streets of freight and industrial towns.
use super::*;

#[test]
fn cinder_transfer_crane_spans_the_island_inside_the_truck_loop() {
    let board = Board::new(1);
    let mut land = Batch::default();
    let bounds = [
        vec2(0., 0.),
        vec2(0., 226.),
        vec2(150., 238.),
        vec2(150., 0.),
    ]
    .map(|p| p / board.scale);
    board.loading_yard(&mut land, bounds, false, 5);
    let mut ends = [false; 2];
    let mut freight = false;
    for &v in &land.points {
        let p = Vec3::from(v);
        let at = p.xz() * board.scale;
        let h = (p.y - board.surface(p.xz())) * board.scale;
        if at.y > 65. || h < 3.2 {
            continue;
        }
        assert!(
            (42.0..108.0).contains(&at.x) && (1.0..35.0).contains(&at.y),
            "truck loop obstructed at {at}"
        );
        if h > 12. && (at.x - 75.).abs() > 17. {
            ends[usize::from(at.x > 75.)] = true;
        }
        freight |= h < 9. && (at.x - 75.).abs() < 15.;
    }
    assert!(
        ends == [true, true] && freight,
        "missing transfer bridge or load"
    );
}

#[test]
fn cinder_through_pad_has_two_clear_street_connections() {
    let board = Board::new(1);
    let mut land = Batch::default();
    let bounds = [
        vec2(0., 0.),
        vec2(0., 150.),
        vec2(180., 150.),
        vec2(180., 0.),
    ]
    .map(|p| p / board.scale);
    board.loading_yard(&mut land, bounds, false, 5);
    for fraction in [0.19, 0.81] {
        let mut reached = false;
        for &v in &land.points {
            let p = Vec3::from(v);
            let pos = p.xz() * board.scale;
            if (pos.x - 180. * fraction).abs() < 7. && pos.y < 24. {
                let height = (p.y - board.surface(p.xz())) * board.scale;
                assert!(height < 0.4, "load obstructs gate at {pos}");
                reached |= pos.y < -12. && (height - 0.17).abs() < 0.01;
            }
        }
        assert!(reached, "missing entrance at {fraction}");
    }
}

#[test]
fn cinder_loading_aprons_fade_toward_the_graded_edges() {
    let board = Board::new(1);
    let mut land = Batch::default();
    let bounds = [
        vec2(0., 0.),
        vec2(0., 150.),
        vec2(180., 150.),
        vec2(180., 0.),
    ]
    .map(|p| p / board.scale);
    board.loading_yard(&mut land, bounds, false, 5);
    let mut shades = std::collections::BTreeSet::new();
    for (v, colour) in land.points.iter().zip(&land.colors) {
        let p = Vec3::from(*v);
        if ((p.y - board.surface(p.xz())) * board.scale - 0.14).abs() < 0.005 {
            shades.insert((colour[0] * 255.).round() as i32);
        }
    }
    assert!(shades.len() >= 8, "hard apron {shades:?}");
}

pub(super) fn is_yard(kind: Settlement, seed: usize) -> bool {
    matches!(
        kind,
        Settlement::Steelworks | Settlement::Works | Settlement::Port | Settlement::Depot
    ) && !seed.is_multiple_of(3)
}

impl Board {
    pub(super) fn loading_yard(
        &self,
        land: &mut Batch,
        [a, b, c, d]: [Vec2; 4],
        spoil: bool,
        seed: usize,
    ) {
        let u = self.scale.recip();
        let up = Vec3::Y * u;
        let at = |x: f32, z: f32| a.lerp(b, z).lerp(d.lerp(c, z), x);
        let lateral = (d - a).normalize();
        let inward = lateral.perp();
        let key = woods::pattern((a * self.scale).round().as_ivec2());
        let layout_id = ((key >> 6) % 4) as usize;
        let apron = if spoil {
            0x87644d
        } else {
            [0x766452, 0x666461, 0x7c6d56, 0x6f645f][layout_id]
        };
        // Leave the surveyed frontage intact. The outer spread of gravel
        // follows the turning radius of the trucks and grades into the
        // compacted soil below it, with shorter runs behind narrow loads.
        let start = land.points.len();
        let soil = tint(
            if spoil { 0x624c42 } else { 0x524f4f },
            0.87 + 0.1 * (seed % 4) as f32,
        );
        let centre = at(0.50, 0.39);
        let section = |i: usize| {
            let k = woods::pattern(ivec2(key as i32, i as i32));
            let axis = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.);
            let corner = [0.52, 0.83, 0.38, 0.62][layout_id];
            let x = axis.x.signum() * axis.x.abs().powf(corner);
            let y = axis.y.signum() * axis.y.abs().powf(corner);
            let depth = if y < 0. {
                0.33
            } else {
                [0.27, 0.42, 0.35, 0.34 + 0.11 * x][layout_id]
            };
            let spread = 0.90 + 0.15 * woods::byte(k, 0);
            let edge = at(0.50 + x * 0.46 * spread, 0.39 + y * depth * spread);
            (centre.lerp(edge, 0.60 + 0.22 * woods::byte(k, 2)), edge)
        };
        let mut last = section(0);
        for i in 1..=24 {
            let next = section(i % 24);
            let (lo, hi) = last;
            let (near, far) = next;
            self.drape(land, [centre, lo, near, centre], 0.14, apron);
            let inside = (near - lo).normalize().perp();
            let outside = (far - hi).normalize().perp();
            self.drape_surface([lo, hi, far, near], 0.14, |tri| {
                let shades = tri.map(|v| {
                    let p = v.xz();
                    let a = (p - lo).dot(inside).abs();
                    let b = (p - hi).dot(outside).abs();
                    let dust = woods::pattern((p * self.scale).round().as_ivec2());
                    mix(
                        apron,
                        tint(soil, 0.90 + 0.20 * woods::byte(dust, 1)),
                        a / (a + b).max(1e-5),
                    )
                });
                land.colored_tri(tri[0], tri[1], tri[2], shades);
            });
            last = next;
        }
        let mirror = seed.is_multiple_of(2);
        let layout = |x, z| at(if mirror { x } else { 1. - x }, z);
        let gate = layout(0.19, 0.);
        let turn = [0.0, 0.07, -0.04, 0.02][layout_id] * if self.id == 1 { 0.38 } else { 1. };
        // The wider airport strips have room to return to the same
        // street through a second gate. Both mouths stay on the original
        // frontage, clear of the screened back and the cargo at z >= .38.
        let airport = self.id == 1 && !spoil;
        let broad = airport
            && a.distance(d) >= 80. * u
            && (b - a).dot(inward).min((c - d).dot(inward)) >= 78. * u;
        let through = broad && lateral.x.abs() > 0.9;
        let exit = layout(0.81, 0.);
        let returning = [
            gate - inward * 13. * u,
            gate,
            layout(0.19, 0.07),
            layout(0.21, 0.13),
            layout(0.26, 0.175),
            layout(0.34, 0.195),
            layout(0.66, 0.195),
            layout(0.74, 0.175),
            layout(0.79, 0.13),
            layout(0.81, 0.07),
            exit,
            exit - inward * 13. * u,
        ];
        let delivery = [
            gate - inward * 13. * u,
            gate,
            layout(0.19, 0.07),
            layout(0.21, 0.12),
            layout(0.25, 0.16),
            layout(0.31, 0.19),
            layout(0.46, 0.20 + turn),
            layout(0.69, 0.19 + turn * 0.65),
            layout(0.82, 0.22 - turn),
        ];
        let route = if through {
            &returning[..]
        } else {
            &delivery[..]
        };
        // Round the wheel paths between the gates. Keep the gate centres
        // exact, and interpolate the changing width and traffic wear too.
        let mut path: Vec<(Vec2, f32, f32)> = Vec::with_capacity(route.len() * 3);
        for (i, &p) in route.iter().enumerate() {
            let station = if through {
                i.min(route.len() - 1 - i)
            } else {
                i
            };
            let width = [9., 6.5, 6.4, 6.7, 6.3, 6.1, 6., 5., 3.4][station];
            let wear = [0.12, 0.68, 0.85, 1., 0.92, 0.86, 0.69, 0.46, 0.][station];
            if airport && i > 1 && i + 1 < route.len() && !(through && i + 2 == route.len()) {
                let lo = route[i - 1].midpoint(p);
                let hi = route[i + 1].midpoint(p);
                for t in [0., 0.33, 0.67] {
                    path.push((lo.lerp(p, t).lerp(p.lerp(hi, t), t), width, wear));
                }
                if i + 2 == route.len() || (through && i + 3 == route.len()) {
                    path.push((hi, width, wear));
                }
            } else {
                path.push((p, width, wear));
            }
        }
        let section = |i: usize| {
            let normal = (path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0)
                .normalize()
                .perp()
                * u;
            let (p, width, _) = path[i];
            [-width, -3., -1.6, 1.6, 3., width].map(|w| p + normal * w)
        };
        for i in 0..path.len() - 1 {
            let (p, q) = (section(i), section(i + 1));
            let wear = if through {
                path[i].2.min(path[i + 1].2)
            } else {
                path[i].2
            };
            for j in 0..5 {
                let tracks = j == 1 || j == 3;
                let ink = tint(
                    apron,
                    if tracks {
                        1. - 0.33 * wear
                    } else {
                        1. + 0.05 * wear
                    },
                );
                self.drape(land, [p[j], q[j], q[j + 1], p[j + 1]], 0.17, ink);
            }
        }
        land.gravel(start, self.id);
        // A pair of painted kerb ends frames each truck entrance.
        let block = |mesh: &mut Batch, centre: Vec2, y: f32, w: f32, h: f32, depth: f32, ink| {
            let size = if lateral.x.abs() > 0.5 {
                vec3(w, h, depth)
            } else {
                vec3(depth, h, w)
            };
            mesh.block(point(centre, self.surface(centre)) + up * y, size * u, ink);
        };
        for mouth in [Some(gate), through.then_some(exit)].into_iter().flatten() {
            for s in [-1., 1.] {
                let post = mouth + lateral * s * 10. * u + inward * 4. * u;
                block(land, post, 0.84, 2., 2., 7., 0x484444);
                block(land, post, 1.95, 2., 0.3, 5.8, 0xc69242);
            }
        }
        if through {
            let depth = [0.29, 0.71].map(|x| (at(x, 0.175) - a).dot(inward) / u);
            let end = (depth[0].min(depth[1]) - 10.).min(31.);
            let half = (a.distance(d) / u * 0.157).min(29.);
            if end >= 20. && half >= 17. {
                self.transfer_crane(land, a.midpoint(d), inward, half, end);
            }
        }
        if spoil {
            let count = 2 + seed % 4;
            for i in 0..count {
                let k = woods::pattern(ivec2(seed as i32, i as i32));
                let p = layout(
                    0.17 + i as f32 * 0.66 / (count - 1) as f32,
                    0.38 + 0.15 * woods::byte(k, 1),
                );
                let h = (8. + 9. * woods::byte(k, 0)) * u;
                land.taper(
                    point(p, self.surface(p) - h * 0.6),
                    h * (1.12 + 0.48 * woods::byte(k, 2)),
                    h * 0.31,
                    h * 1.29,
                    7,
                    [0x483d39, 0x604639, 0x39363a][k as usize % 3],
                );
            }
            return;
        }
        // Each gang leaves an aisle to one side of its load. Alternate
        // between pipe racks, strapped tarps and stacked steel boxes.
        let columns = ((a.distance(d).min(b.distance(c)) / u) / 35.)
            .floor()
            .clamp(2., 5.) as i32;
        // Pallets wait on stencilled bays only in the dispatch yards.
        // The pipe yard has an uncluttered sweep beside its longer loads.
        if layout_id == 0 || layout_id == 2 {
            let start = land.points.len();
            for i in 0..=columns {
                let x = 0.13 + i as f32 * 0.74 / columns as f32;
                let p = layout(x, 0.33);
                let q = layout(x, 0.56);
                let width = lateral * (0.46 * u);
                self.drape(
                    land,
                    [p - width, q - width, q + width, p + width],
                    0.162,
                    mix(apron, 0xd5af65, 0.57),
                );
            }
            land.gravel(start, self.id);
        }
        for i in 0..columns {
            let local = woods::pattern(ivec2(key as i32, i));
            let x = 0.20 + 0.60 * (i as f32 / (columns - 1) as f32);
            let z = 0.38 + 0.16 * woods::byte(local, 1);
            let p = layout(x, z);
            let side = lateral * u;
            let across = inward * u;
            if broad && inward.x < -0.9 {
                // The west yard stages cable drums on pairs of timber
                // bearers. Leave a clear loading aisle in front of them.
                let centre = layout(x, 0.46);
                let count = if i == 1 { 1 } else { 2 };
                for s in [-1., 1.] {
                    block(land, centre + side * s * 3., 0.45, 1.3, 0.85, 18., 0x74513d);
                }
                for j in 0..count {
                    let q = centre + across * (j as f32 - 0.5) * 9.;
                    let floor = point(q, self.surface(q));
                    let paint = [0xc28439, 0x908675, 0x8f492d][(i + j) as usize % 3];
                    for (height, radius, depth, dye) in [
                        (0.8, 4.1, 0.6, paint),
                        (1.4, 3.43, 3.2, 0x34343a),
                        (4.6, 4.1, 0.6, tint(paint, 1.17)),
                        (5.2, 1.35, 0.16, 0x423f3a),
                    ] {
                        land.taper(
                            floor + up * height,
                            radius * u,
                            radius * u,
                            depth * u,
                            10,
                            dye,
                        );
                    }
                }
                continue;
            }
            let n = (key % 3 + i as u32) % 3;
            let colour = [0x995237, 0x4c6672, 0x897353, 0x455951][(local >> 4) as usize % 4];
            if n == 0 {
                for row in [-1., 0., 1.] {
                    block(
                        land,
                        p + across * row * 2.1,
                        1.1,
                        17. + row,
                        2.7,
                        1.9,
                        0x665346,
                    );
                }
                for s in [-1., 1.] {
                    block(land, p + side * s * 5.4, 2.51, 0.8, 0.35, 6.4, 0xb1a086);
                }
            } else if n == 1 {
                block(land, p, 1.95, 12., 4.6, 7., colour);
                block(land, p, 4.35, 10.8, 0.45, 6.5, tint(colour, 1.29));
                for s in [-1., 1.] {
                    block(land, p + side * s * 3.3, 4.66, 0.68, 0.23, 7.1, 0x342e29);
                }
                if key & 1 == 0 {
                    block(land, p + across * 7., 1.13, 7., 2.8, 4., 0x977448);
                }
            } else {
                let h = if local & 1 == 0 { 6. } else { 3.8 };
                for j in 0..=usize::from(local & 2 == 0) {
                    let q = p + across * j as f32 * 7.;
                    block(land, q, 0.5 * h - 0.35, 14., h + 0.7, 5.8, colour);
                    block(land, q, h, 13., 0.48, 5., tint(colour, 1.28));
                    for s in [-1., 1.] {
                        block(
                            land,
                            q + side * s * 6.4,
                            h + 0.18,
                            0.55,
                            0.34,
                            5.8,
                            0x9a9d94,
                        );
                    }
                }
            }
        }
    }

    // A travelling portal handles the loads inside the truck circuit.
    // Its runway is shorter than the swept clearance of either bend.
    fn transfer_crane(&self, land: &mut Batch, front: Vec2, inward: Vec2, half: f32, end: f32) {
        let u = self.scale.recip();
        let floor = self.surface(front + inward * end * 0.5 * u);
        let at =
            |x: f32, y: f32, z: f32| point(front + (Vec2::X * x + inward * z) * u, floor + y * u);
        let amber = 0xe99732;
        let ink = 0x32393e;
        let rail = 0xbcb5a1;
        let mid = end * 0.57;
        let pad = [
            (-half - 3., 2.),
            (-half - 3., end),
            (half + 3., end),
            (half + 3., 2.),
        ]
        .map(|(x, z)| at(x, 0., z).xz());
        self.drape(land, pad, 0.195, 0x6f6960);
        let part =
            |land: &mut Batch, x, y, z, w, h, d, c| land.block(at(x, y, z), vec3(w, h, d) * u, c);
        for sign in [-1., 1.] {
            let x = sign * half;
            part(land, x, 0.3, 1. + end * 0.5, 3.8, 0.9, end - 2., ink);
            part(land, x, 0.84, 1. + end * 0.5, 1.3, 0.35, end - 2., rail);
            part(land, x, 1.65, mid, 3.5, 1.8, 14., 0x874435);
            for side in [-1., 1.] {
                let r = water::METRES;
                industry::beam(
                    land,
                    at(x, 2., mid + side * 5.5) * r,
                    at(x, 14., mid + side * 2.) * r,
                    2.2 * u * r,
                    2.1 * u * r,
                    amber,
                );
            }
            // Twin girders, inspection deck and striped ends.
            let z = mid + sign * 2.;
            part(land, 0., 14., z, 2. * half + 4., 3.2, 2.6, amber);
            part(land, 0., 15.73, z, 2. * half + 3., 0.34, 0.63, rail);
            part(land, x, 14., mid, 4., 3.2, 7.3, 0xbc4c27);
            part(land, x, 15.69, mid, 1.6, 0.25, 7.3, 0xf3d688);
        }
        let hook = half * 0.36;
        part(land, hook, 16.6, mid, 8., 2.1, 8.4, 0x275a63);
        part(land, hook, 18., mid, 6.2, 0.8, 6.4, 0xc2d1bc);
        for dx in [-2., 2.] {
            part(land, hook + dx, 10., mid, 0.45, 9., 0.45, ink);
        }
        part(land, hook, 6., mid, 9., 1.1, 1.6, amber);
        // One teal freight box and two shorter banded packing cases.
        for (x, z, w, paint) in [
            (hook, mid, 11., 0x27606a),
            (-half * 0.45, 7., 9., 0xb45b36),
            (-half * 0.38, end - 5., 11., 0x426478),
        ] {
            part(land, x, 2.3, z, w, 4.4, 6., paint);
            part(land, x, 4.6, z, w - 0.6, 0.52, 5.6, tint(paint, 1.3));
            for sign in [-1., 1.] {
                part(land, x + w * 0.32 * sign, 4.92, z, 0.66, 0.28, 6., 0xe3c79b);
            }
        }
    }
}
