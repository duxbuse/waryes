//! The exposed return main at the Red Hill road cut.
use super::*;

pub(in crate::terrain) fn ironstone(
    board: &Board,
    land: &mut Batch,
    p: Vec2,
    axis: Vec2,
    radius: f32,
    key: u32,
) {
    let start = land.points.len();
    let r = radius / METRES;
    let shade = mix(0x68463c, 0x9e6445, byte(key, 0));
    let sand = mix(shade, 0xc99870, 0.56);
    let height = 0.25 + 0.13 * byte(key, 1);
    let width = 0.47 + 0.41 * byte(key, 3);
    let sides = if radius > 2. { 11 } else { 7 };
    let at = |v: Vec2, lift: f32| {
        let q = p + axis.rotate(v * vec2(1., width)) * r;
        point(q, board.surface(q) + lift * r)
    };
    // A broken slab with a sloping cap. Sink the skirt into the soil
    // and cut back the upper faces by different amounts on each side.
    let edge = |i: i32| {
        let h = pattern(ivec2(key as i32, i + 71));
        let angle =
            (byte(key, 2) - i as f32 - 0.46 * byte(h, 0)) * std::f32::consts::TAU / sides as f32;
        let ray = Vec2::from_angle(angle) * (0.76 + 0.39 * byte(h, 1));
        let top = height * (0.82 + 0.17 * byte(h, 2) + 0.12 * ray.x);
        let shoulder = 0.46 + 0.26 * byte(h, 3);
        let stratum = top * (0.41 + 0.18 * byte(h, 0));
        [
            at(ray, -0.046),
            at(ray * (shoulder + 0.18), stratum),
            at(ray * (shoulder + 0.12), stratum + 0.026),
            at(ray * shoulder, top),
        ]
    };
    let cap = at(Vec2::ZERO, height);
    let mut last = edge(0);
    for i in 1..=sides {
        let next = edge(i % sides);
        let [a, b, c, d] = last;
        let [e, f, g, h] = next;
        let variation = byte(pattern(ivec2(key as i32, i)), 2);
        let face = tint(shade, 0.81 + 0.31 * variation);
        land.gradient(a, e, f, b, tint(shade, 0.54), face);
        if radius > 2. {
            // The pale mineral seam runs out where the face has crumbled.
            land.quad(b, f, g, c, mix(face, sand, variation * 0.82));
            land.gradient(c, g, h, d, face, sand);
        } else {
            land.gradient(b, f, h, d, face, sand);
        }
        land.colored_tri(d, h, cap, [sand, sand, tint(sand, 1.08)]);
        last = next;
    }
    if radius > 2. {
        // Chips collect in small fans at the foot of fractured faces.
        for i in 0..13 {
            let k = pattern(ivec2(key as i32, i + 133));
            let turn = std::f32::consts::TAU * byte(k, 0);
            let offset = Vec2::from_angle(turn) * (0.85 + 0.31 * byte(k, 2));
            let chip = p + axis.rotate(offset * vec2(1., width)) * r;
            board.outcrop(
                land,
                chip,
                axis,
                r * board.scale * (0.04 + 0.07 * byte(k, 3)),
                k,
            );
        }
    }
    land.rock(start);
    land.root(start, p);
}

#[test]
fn ironstone_has_buried_edges_and_a_broad_weathered_top() {
    let board = Board::new(2);
    let p = vec2(-5440., -1735.) / METRES;
    let radius = 5.;
    for seed in 0..24 {
        let mut rock = Batch::default();
        ironstone(
            &board,
            &mut rock,
            p,
            Vec2::X,
            radius,
            pattern(ivec2(seed, 3)),
        );
        let mut buried = false;
        let mut crest = Vec::new();
        for [x, y, z] in rock.points {
            let q = vec2(x, z);
            let lift = (y - board.surface(q)) * METRES;
            assert!(p.distance(q) * METRES < 1.3 * radius);
            buried |= lift < 0.;
            if lift > 0.12 * radius && !crest.contains(&q) {
                crest.push(q);
            }
        }
        assert!(crest.len() >= 6, "single peak at seed {seed}");
        assert!(buried);
    }
}

pub(in crate::terrain::regions) fn red_hill(board: &Board, geo: &mut Geometry) {
    pump_rails(board, &mut geo.land);
    let along = vec2(11., 9.).normalize();
    let across = -along.perp();
    let at =
        |run: f32, offset: f32| (vec2(-5600., -1800.) + along * run + across * offset) / METRES;
    let land = &mut geo.land;
    mill_verges(board, land);

    // Fractured ironstone follows the lips of the two existing cuts. Low
    // scatter thins out towards the turning circle and service roads.
    for (run, offset, length) in [
        (47., 44., 43.),
        (114., 58., 67.),
        (167., 44., 75.),
        (256., 53., 59.),
        (68., -65., 62.),
        (131., -28., 47.),
        (159., -67., 66.),
        (263., -43., 73.),
    ] {
        let seed = pattern(ivec2(run as i32, offset as i32));
        for i in 0..11 {
            let h = pattern(ivec2(seed as i32, i));
            let t = (i as f32 + byte(h, 0)) / 11.;
            let centre = at(
                run + length * (t - 0.5),
                offset + 13. * (byte(h, 2) - 0.5) + 4. * (t * 5.).sin(),
            );
            let axis = along.rotate(Vec2::from_angle(0.57 * (byte(h, 1) - 0.5)));
            for j in 0..7 {
                let key = pattern(ivec2(h as i32, j));
                let p = centre
                    + (along * (byte(key, 0) - 0.5) * 9. + across * (byte(key, 1) - 0.5) * 15.)
                        / METRES;
                let radius = if j == 0 {
                    3.2 + 3.1 * byte(h, 3)
                } else {
                    0.31 + byte(key, 2) * 1.56
                };
                if !board.clear_roadside(p, (radius * 1.3).max(4.5) / METRES) {
                    continue;
                }
                if j == 1 && key % 4 == 1 {
                    board.thicket(land, p, radius * 1.6 / METRES, key);
                } else if j == 2 || j == 3 {
                    board.grass_clump(land, p, key);
                } else {
                    ironstone(board, land, p, axis, radius, key);
                }
            }
        }
    }

    // Sections of faded blue pipe with a rusted flange at each concrete
    // saddle. Both ends turn down into the bank beside inspection valves.
    let mut previous = None;
    let axis = point(along, 0.);
    for i in 0..=7 {
        let p = at(68. + i as f32 * 12., 30.);
        if !board.clear_roadside(p, 3. / METRES) {
            previous = None;
            continue;
        }
        let foot = point(p, board.surface(p)) * METRES;
        let joint = foot + Vec3::Y * 1.91;
        let cross = point(across, 0.);
        industry::beam(
            land,
            foot - cross * 1.35 + Vec3::Y * 0.51,
            foot + cross * 1.35 + Vec3::Y * 0.51,
            1.56,
            1.62,
            0x907d68,
        );
        if let Some(prev) = previous {
            industry::beam(land, prev, joint, 1.36, 1.36, 0x536464);
            let mid = joint.midpoint(prev);
            industry::beam(
                land,
                mid - axis * 0.17,
                mid + axis * 0.17,
                1.48,
                1.48,
                0x313c3f,
            );
        }
        industry::beam(
            land,
            joint - axis * 0.34,
            joint + axis * 0.34,
            1.66,
            1.66,
            0x843c25,
        );
        if i == 0 || i == 7 {
            let valve = joint + cross * 2.6;
            industry::beam(land, joint, valve, 1.37, 1.37, 0x566b65);
            for (h, radius, height, colour) in [
                (-3., 0.88, 3.84, 0x384447),
                (0.84, 0.38, 0.9, 0x6d5b49),
                (1.74, 1.04, 0.26, 0xc56223),
                (2., 0.32, 0.24, 0x423930),
            ] {
                land.taper(
                    (valve + Vec3::Y * h) / METRES,
                    radius / METRES,
                    radius / METRES,
                    height / METRES,
                    9,
                    colour,
                );
            }
        }
        previous = Some(joint);
    }
}

fn mill_verges(board: &Board, land: &mut Batch) {
    for sign in [-1., 1.] {
        for (a, b, count) in MILL_BEDS {
            for i in 0..count {
                let key = pattern(ivec2(a.x as i32, i));
                let t = (i as f32 + 0.26 + byte(key, 0) * 0.48) / count as f32;
                let p = (a.lerp(b, t) + Vec2::Y * (4. * byte(key, 1) - 2.)) * sign / METRES;
                if !board.clear_roadside(p, 5. / METRES)
                    || board.map.structure_at(board.pos(p)).is_some()
                {
                    continue;
                }
                let shade = [0xb07d3f, 0x927337, 0xb48c52, 0x975734][key as usize % 4];
                board.plant_tree(
                    land,
                    p,
                    (6. + 3. * byte(key, 2)) / METRES,
                    (2.6 + byte(key, 3)) / METRES,
                    shade,
                    Species::Birch,
                );
                if !key.is_multiple_of(3) {
                    board.thicket(land, p + vec2(4., -1.) * sign / METRES, 1.8 / METRES, key);
                }
            }
        }
        // A roofed bench at the works stop. Two stone gateposts mark
        // the path into the flats across the road.
        let mut part = |x, z, y, size: Vec3, ink| {
            let p = vec2(x, z) * sign / METRES;
            land.block(point(p, board.surface(p) + y / METRES), size / METRES, ink);
        };
        for side in [-1., 1.] {
            let x = 6159. + side * 3.;
            part(x, 1702., 0.86, vec3(1., 2., 1.), 0x776351);
            part(x, 1702., 1.94, vec3(1.3, 0.25, 1.3), 0xb79770);
            part(
                6068. + side * 3.,
                1794.,
                1.46,
                vec3(0.42, 3.2, 0.42),
                0x3d3933,
            );
        }
        part(6068., 1794.6, 0.47, vec3(5.8, 0.8, 0.75), 0x864930);
        part(6068., 1794.6, 3., vec3(7.8, 0.35, 3.6), 0x453936);
        part(6068., 1794.6, 3.28, vec3(7.6, 0.24, 3.4), 0x9b5133);
    }
}

#[test]
fn red_hill_has_planting_flanking_the_highway() {
    let board = Board::new(2);
    let mut geo = Geometry::default();
    red_hill(&board, &mut geo);
    for &[x, _, z] in &geo.land.points {
        let p = vec2(x, z);
        if x.abs() * METRES > 5800. {
            assert!(
                !near_lane(board.map, p * board.scale, false, 0.),
                "highway obstruction at {}",
                p * METRES
            );
        }
    }
    for side in [-1., 1.] {
        for at in [vec2(6030., 1795.), vec2(6050., 1712.)] {
            assert!(
                geo.land.points.iter().any(|&[x, y, z]| {
                    (vec2(x, z) * METRES - at * side).length() < 35.
                        && (y - board.surface(vec2(x, z))) * METRES > 2.
                }),
                "missing verge at {at:?} on side {side}"
            );
        }
    }
}
