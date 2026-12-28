use super::*;

#[test]
fn the_five_boards_serve_every_entry() {
    assert_eq!(COUNT, 5);
    for i in 0..COUNT {
        let m = get(i);
        assert!((6..=12).contains(&m.zones.len()));
        for start in m.entries.iter().flatten() {
            assert!(m.walkable(*start));
            for zone in m.zones.iter() {
                assert!(m.walkable(zone.pos), "{} {}", m.name, zone.name);
                for fast in [false, true] {
                    let path = m.route(*start, zone.pos, fast);
                    assert_eq!(
                        path.last(),
                        Some(&zone.pos),
                        "{} {:?} -> {}",
                        m.name,
                        start,
                        zone.name
                    );
                    let mut prev = *start;
                    for &next in &path {
                        assert!(
                            m.segment_open(prev, next),
                            "{} {:?} -> {:?}",
                            m.name,
                            prev,
                            next
                        );
                        prev = next;
                    }
                }
            }
        }
    }
}

#[test]
fn towns_stand_on_land_and_clear_of_traffic() {
    let mut invalid = vec![];
    for i in 0..COUNT {
        let m = get(i);
        for b in &m.buildings {
            let scale = m.size / 100.;
            let diagonal = length(b.size, [0., 0.]) * 0.5;
            if m.road_distance(b.pos) < scale * ROAD_RADIUS + diagonal * 0.8
                || m.shore(b.pos) < diagonal
            {
                invalid.push((m.name, b.pos.map(|v| v / scale)));
            }
        }
    }
    assert!(invalid.is_empty(), "{invalid:?}");
}

#[test]
fn the_layouts_change_the_routes_and_scoring() {
    for i in 0..COUNT {
        let m = get(i);
        assert!(m.buildings.len() >= 20);
        assert!(m.groves.len() >= 8);
        for other in (0..i).map(get) {
            assert_ne!(m.roads, other.roads);
            assert_ne!(
                m.zones.iter().map(|z| z.points).collect::<Vec<_>>(),
                other.zones.iter().map(|z| z.points).collect::<Vec<_>>()
            );
        }
    }
}

// Keep the 10 km prototype available to tests without assigning a public map ID.
fn black_isle_scales() -> [&'static Map; 2] {
    static SMALL: OnceLock<Map> = OnceLock::new();
    let small = SMALL.get_or_init(|| {
        Map::read(
            &atlas::Plate {
                size: 10_000,
                ..atlas::PLATES[0]
            },
            None,
        )
    });
    [small, get(0)]
}

#[test]
fn river_orders_detour_to_crossings_and_refuse_open_water() {
    for m in black_isle_scales() {
        let at = |x, z| [x, z].map(|v| v * m.size / 100.);
        let start = at(23., 13.);
        let water = at(11., 13.);
        assert!(!m.walkable(water));
        assert!(m.route(start, water, false).is_empty());
        assert!(m.route(start, at(-23., 13.), false).len() > 1);
        assert!(m.clear_sight(at(-2.5, 0.), at(2.5, 0.)));
        assert!(!m.clear_sight(at(-34., -21.), at(-34., -2.)));
        assert!(!m.walkable([f32::NAN, 0.]));
        assert!(m.route([0., 0.], [f32::INFINITY, 0.], true).is_empty());
    }
}

#[test]
fn intervening_roofs_block_sight_until_destroyed() {
    for map in black_isle_scales() {
        let site = map
            .buildings
            .iter()
            .find(|b| b.name == "Saint Orra")
            .unwrap();
        let shrine = site.pos;
        // The prototype uses the entire district as a roof. On a playable
        // board the landmark is surrounded by streets and individual houses.
        let scale = if map.index.is_some() {
            site.landmark_scale() * map.size / 45000.
        } else {
            map.size / 100.
        };
        let at = |x: f32, z: f32| [shrine[0] + x * scale, shrine[1] + z * scale];
        let west = at(-1.8, 0.);
        let east = at(1.8, 0.);
        let north = at(0., -1.6);
        assert!(map.clear_sight(west, shrine));
        assert!(map.clear_sight(shrine, east));
        assert!(!map.clear_sight(west, east));
        assert!(!map.clear_sight(east, west));
        assert!(map.clear_sight(north, shrine));
        assert!(!map.clear_sight(north, at(0., 1.6)));
        assert!(map.clear_sight_with(west, east, |id| {
            map.roof(id).is_none_or(|(pos, _, _)| pos != shrine)
        }));
        assert!(map.clear_sight(at(-1.8, 1.65), at(1.8, 1.65)));
    }
}

#[test]
fn no_peak_hides_the_ground_from_the_overhead_camera() {
    for i in 0..COUNT {
        let map = get(i);
        let mut maximum: f32 = 0.;
        for j in 0..map.samples.len() - SIDE {
            maximum = maximum
                .max((map.samples[j].y - map.samples[j + SIDE].y).abs() * 2. * MID / map.size);
        }
        assert!(maximum * 0.75 < 1.);
    }
}

#[test]
fn abbey_has_a_fast_route_to_its_southern_hamlet() {
    let isle = get(0);
    let scale = isle.size / 100.;
    let start = [-4.1, -2.1].map(|v| v * scale);
    let end = [-4.1, 1.7].map(|v| v * scale);
    let path = isle.route(start, end, true);
    assert!(!isle.paved(start) && !isle.paved(end));
    assert_eq!(isle.route(start, end, false), vec![end]);
    assert_eq!(path.last(), Some(&end));
    assert!(path.len() >= 3);
    assert!(path[..path.len() - 1].iter().all(|&p| isle.paved(p)));
}

#[test]
fn highways_run_clear_between_entries_and_junctions() {
    let mut dead_ends = Vec::new();
    for map in (0..COUNT).map(get) {
        for &road @ [a, b] in &map.roads {
            assert!(map.segment_open(a, b), "{} blocked {road:?}", map.name);
            for end in road {
                let joins = map
                    .roads
                    .iter()
                    .chain(&map.secondary_roads)
                    .any(|&other| other != road && offset(end, other) < 0.01);
                if !joins && !map.entries.iter().flatten().any(|&p| p == end) {
                    dead_ends.push((map.name, end));
                }
            }
        }
    }
    assert!(dead_ends.is_empty(), "{dead_ends:?}");
}

#[test]
fn secondary_roads_stay_on_land_and_stop_clear_of_buildings() {
    for m in (0..COUNT).map(get) {
        for (i, &edge) in m.secondary_roads.iter().enumerate() {
            let [a, b] = edge;
            assert!(length(a, b) > 100. && m.segment_open(a, b));
            assert!(
                !m.secondary_roads[..i]
                    .iter()
                    .any(|&earlier| earlier == edge || earlier == [b, a])
            );
            let steps = (length(a, b) / 20.).ceil() as usize;
            for j in 0..=steps {
                let p = interpolate(a, b, j as f32 / steps as f32);
                assert!(
                    m.paved(p) && m.shore(p) > 50.,
                    "{} {edge:?} at {p:?}",
                    m.name
                );
                for b in &m.buildings {
                    assert!(
                        (0..2).any(|k| (b.pos[k] - p[k]).abs() >= b.size[k] * 0.5 - 0.01),
                        "{} {edge:?} enters {b:?}",
                        m.name
                    );
                }
            }
        }
    }
}

#[test]
fn each_town_has_multiple_exits_a_highway_connection_and_a_neighbour() {
    for (id, plate) in atlas::PLATES.iter().enumerate() {
        let map = get(id);
        let mut links = std::collections::BTreeSet::new();
        for chain in plate.lanes {
            let towns = chain
                .iter()
                .filter_map(|&(x, z)| plate.towns.iter().position(|&(u, v, ..)| x == u && z == v))
                .collect::<Vec<_>>();
            for pair in towns.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(
                    links.insert((a.min(b), a.max(b))),
                    "{} duplicates {a}–{b}",
                    map.name
                );
            }
        }
        let mut counts = [0; 5];
        for (id, site) in map.buildings.iter().enumerate() {
            assert!(
                links.iter().any(|&(a, b)| id == a || id == b),
                "{} isolated {site:?}",
                map.name
            );
            let exits = site.portals();
            let count = exits
                .iter()
                .filter(|p| map.secondary_roads.iter().any(|edge| edge.contains(p)))
                .count();
            counts[count] += 1;
            assert!(count >= 2, "{} single exit at {site:?}", map.name);

            // Check the 22 metre wide highway pavement itself. Its navigation
            // corridor extends far beyond the edges of the physical road.
            assert!(
                map.secondary_roads.iter().any(|&[a, b]| {
                    if !exits.contains(&a) && !exits.contains(&b) {
                        return false;
                    }
                    let steps = (length(a, b) / 20.).ceil() as usize;
                    (0..=steps).any(|j| {
                        let p = interpolate(a, b, j as f32 / steps as f32);
                        map.roads.iter().any(|&road| offset(p, road) <= 11.)
                    })
                }),
                "{} missing highway access at {site:?}",
                map.name
            );
        }
        let km = |roads: &[[Point; 2]]| {
            roads
                .iter()
                .map(|&[a, b]| length(a, b) / 1000.)
                .sum::<f32>()
        };
        println!(
            "{} • {:.1} km main + {:.1} km secondary • {} town pairs • districts by exit count {counts:?}",
            map.name,
            km(&map.roads),
            km(&map.secondary_roads),
            links.len()
        );
    }
}

#[test]
fn a_short_road_detour_only_pays_for_units_with_enough_road_speed() {
    let map = get(0);
    let start = [-9455.56, 111.11];
    let end = [-8566.67, 111.11];
    assert_eq!(map.route_with_field_cost(start, end, 1.2), vec![end]);
    let path = map.route_with_field_cost(start, end, 80. / 55.);
    assert_eq!(path.last(), Some(&end));
    assert!(path.len() >= 3, "{path:?}");
    assert!(path[..path.len() - 1].iter().all(|&p| map.highway(p)));
}

#[test]
fn fast_move_stays_on_the_highway_from_the_west_gate_to_the_abbey() {
    let map = get(0);
    let start = map.entries[0][1];
    let end = [0., 0.];
    let path = map.route(start, end, true);
    assert_eq!(path.last(), Some(&end));
    let mut a = start;
    for &b in &path {
        let steps = (length(a, b) / 10.).ceil() as usize;
        for i in 0..steps {
            let p = interpolate(a, b, i as f32 / steps as f32);
            assert!(
                map.roads.iter().any(|&edge| offset(p, edge) <= 11.),
                "{p:?} off highway on {path:?}"
            );
        }
        a = b;
    }
}

#[test]
fn fast_orders_follow_the_west_bank_road_around_the_bend() {
    let isle = get(0);
    let scale = isle.size / 100.;
    let abbey = isle.nearby_ground([-4. * scale, -4. * scale]).unwrap();
    let jetty = isle.nearby_ground([-3. * scale, 23. * scale]).unwrap();
    assert_eq!(isle.route(abbey, jetty, false).last(), Some(&jetty));
    let fast = isle.route(abbey, jetty, true);
    assert_eq!(fast.last(), Some(&jetty));
    assert!(
        fast.iter()
            .any(|&p| p[0] < -4.5 * scale && p[1] > 14. * scale && !isle.road(p) && isle.paved(p))
    );
}

#[test]
fn place_names_are_unique_and_fit_the_inspector() {
    let mut names = std::collections::HashSet::new();
    for id in 0..COUNT {
        for b in &get(id).buildings {
            assert!(!b.name.trim().is_empty() && b.name.len() <= 17);
            assert!(names.insert(b.name), "duplicate place name {}", b.name);
        }
    }
}

#[test]
fn soldiers_cannot_walk_through_the_abbey() {
    let map = get(0);
    let scale = map.size / 100.;
    let west = [-5.15 * scale, -4. * scale];
    let east = [-2.85 * scale, -4. * scale];
    assert!(!map.walkable([-4. * scale, -4. * scale]));
    assert!(!map.segment_open(west, east));
    for fast in [false, true] {
        let path = map.route(west, east, fast);
        assert_eq!(path.last(), Some(&east));
        let mut a = west;
        for b in path {
            assert!(map.segment_open(a, b));
            a = b;
        }
    }
}

#[test]
fn coldwatch_has_two_high_points_with_a_saddle_between_them() {
    let isle = get(0);
    let scale = isle.size / 100.;
    let at = |x: f32, z: f32| isle.height([x * scale, z * scale]);
    let peaks = at(-43., -37.).min(at(-29., -43.));
    let pass = at(-36., -40.);
    let flanks = at(-39., -47.).max(at(-33., -33.));
    assert!(
        peaks > pass + 0.5 * scale && pass > flanks + 0.5 * scale,
        "lower summit {peaks}, pass {pass}, upper flank {flanks}"
    );
}

#[test]
fn ridge_faces_are_bounded_and_taper_to_water_on_every_board() {
    for map in (0..COUNT).map(get) {
        let spacing = map.size / (SIDE - 1) as f32;
        let mut grade: f32 = 0.;
        let mut highest: f32 = 0.;
        let mut at = [0, 0];
        for (i, s) in map.samples.iter().enumerate() {
            assert!(s.y >= 0. && s.y.is_finite());
            if s.shore <= 0. {
                assert_eq!(s.y, 0.);
            }
            highest = highest.max(s.y);
            for step in [1, SIDE] {
                if step == 1 && i % SIDE == 0 {
                    continue;
                }
                if i >= step {
                    let slope = (map.samples[i - step].y - s.y).abs() / spacing;
                    if slope > grade {
                        grade = slope;
                        at = [i % SIDE, i / SIDE];
                    }
                }
            }
        }
        println!(
            "PROFILE {} highest {highest:.1} m, max grade {grade:.3} at {at:?}",
            map.name
        );
        assert!(highest > map.size * 0.03);
        assert!(grade < 1.2, "{} near {at:?} has grade {grade}", map.name);
    }
}

#[test]
fn sight_samples_the_same_diagonal_as_the_rendered_mountains() {
    for map in (0..COUNT).map(get) {
        let spacing = map.size / (SIDE - 1) as f32;
        for j in 0..SIDE - 1 {
            for i in 0..SIDE - 1 {
                let k = j * SIDE + i;
                let centre = [i, j].map(|v| (v as f32 + 0.5 - MID) * spacing);
                // Bevy draws the NW to SE diagonal through the cell centre.
                let expected = (map.samples[k].y + map.samples[k + SIDE + 1].y) * 0.5;
                let offset = (map.height(centre) - expected).abs();
                assert!(offset < 0.02, "{} {centre:?} off by {offset} m", map.name);
            }
        }
    }
}

#[test]
fn woodland_is_distributed_fairly_without_mirroring_the_approaches() {
    for m in (0..COUNT).map(get) {
        let mut land = [0; 2];
        let mut wood = [0; 2];
        let mut mirrored = 0;
        let mut rotated = 0;
        // Measure the baked cover after roads, water and park boundaries.
        // Exclude the shared centre line from the two deployment halves.
        for (i, sample) in m.samples.iter().enumerate() {
            let x = i % SIDE;
            if x == SIDE / 2 || sample.shore <= 0. {
                continue;
            }
            let side = usize::from(x > SIDE / 2);
            land[side] += 1;
            if sample.cover > WOODLAND_THRESHOLD {
                wood[side] += 1;
                let opposite = i - x + (SIDE - 1 - x);
                mirrored += usize::from(m.samples[opposite].cover > WOODLAND_THRESHOLD);
                rotated +=
                    usize::from(m.samples[m.samples.len() - 1 - i].cover > WOODLAND_THRESHOLD);
            }
        }
        let [west, east] = [0, 1].map(|i| wood[i] as f32 / land[i] as f32);
        let overlap = mirrored.max(rotated) as f32 / (wood[0] + wood[1]) as f32;
        let report = format!(
            "{}: {west:.3} west, {east:.3} east, {overlap:.3} overlap",
            m.name
        );
        assert!(
            [west, east].iter().all(|v| (0.24..0.38).contains(v)),
            "{report}"
        );
        assert!((west - east).abs() < 0.03, "{report}");
        assert!(overlap < 0.70, "{report}");
    }
}

#[test]
fn grove_edges_meander_around_a_dense_core() {
    let mut passed = 0;
    for id in 0..COUNT {
        let m = get(id);
        let mut varied = 0;
        let mut deviation = 0.;
        for grove in &m.groves {
            // Measure the extent of each stand relative to its atlas axes,
            // before roads, other stands and shorelines break the outline.
            let radii = (0..96)
                .map(|i| {
                    let (z, x) = (std::f32::consts::TAU * i as f32 / 96.).sin_cos();
                    let [cx, cz] = grove.pos;
                    let [rx, rz] = grove.radii;
                    (1..=80)
                        .rev()
                        .map(|j| j as f32 / 50.)
                        .find(|r| grove.cover([cx + r * x * rx, cz + r * z * rz]) >= 0.5)
                        .unwrap()
                })
                .collect::<Vec<_>>();
            let mean = radii.iter().sum::<f32>() / radii.len() as f32;
            let sigma =
                (radii.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / radii.len() as f32).sqrt();
            if sigma > 0.08 && (0.70..1.).contains(&mean) {
                varied += 1;
            }
            deviation += sigma;
        }
        let wooded = m
            .samples
            .iter()
            .filter(|s| s.cover > WOODLAND_THRESHOLD)
            .count();
        let dense = m.samples.iter().filter(|s| s.cover > 0.5).count();
        println!(
            "{}: {varied}/{} varied, mean radial deviation {:.3}, wooded {wooded}, dense {dense}",
            m.name,
            m.groves.len(),
            deviation / m.groves.len() as f32
        );
        passed += usize::from(varied == m.groves.len());
    }
    assert_eq!(passed, COUNT);
}

#[test]
fn outlying_buildings_have_independent_garrisons_and_doors() {
    use glam::{Vec2, vec2};
    for i in 0..COUNT {
        let map = get(i);
        let metres = map.size / 45_000.;
        let scale = map.size / 100.;
        let mut ids = std::collections::HashSet::new();
        let mut check = |p: Vec2| {
            let id = map
                .structure_at(p.into())
                .unwrap_or_else(|| panic!("{} missing roof at {p}", map.name));
            assert!(ids.insert(id), "{} duplicate roof at {p}", map.name);
            let (centre, _, _) = map.roof(id).unwrap();
            assert!(Vec2::from(centre).distance(p) < 0.01);
            let door = map
                .nearby_ground(centre)
                .unwrap_or_else(|| panic!("{} inaccessible roof at {p}", map.name));
            assert!(map.walkable(door));
            assert!(
                map.clear_sight(centre, door),
                "{} {:?} obstructed at {centre:?} → {door:?}",
                map.name,
                map.facility_name(id)
            );
        };
        for park in map.parks {
            let centre = Vec2::from(park.centre(scale));
            check(centre + vec2(32., -14.) * metres);
            check(centre + vec2(-38., -3.) * metres);
        }
        for lake in map.reservoirs {
            let dam = Vec2::from(lake.dam(scale));
            let dir = (dam.y - lake.centre(scale)[1]).signum();
            check(dam + vec2(0., 12. * dir) * metres);
            check(dam + vec2(0., 94. * dir) * metres);
            check(dam + vec2(33.5, 206. * dir) * metres);
        }
        for &gate in map.entries.iter().flatten() {
            for dir in [-1., 1.] {
                let bay = |x, z| Vec2::from(gate) + vec2(gate[0].signum() * x, z * dir) * metres;
                check(bay(74., GATEHOUSE_OFFSET));
                let mut count = 0;
                for row in 0..3 {
                    for &(x, _) in map.gate_sheds(gate, dir, row) {
                        check(bay(x, 159. + 124. * row as f32));
                        count += 1;
                    }
                }
                assert_eq!(count, 15);
            }
        }
    }
}

#[test]
fn every_roof_has_a_unique_selection_and_walkable_exit() {
    for i in 0..COUNT {
        let map = get(i);
        for id in 0..map.site_count() {
            let (p, _, _) = map.roof(id).unwrap();
            assert_eq!(map.structure_at(p), Some(id), "{} {p:?}", map.name);
            assert!(
                map.nearby_ground(p).is_some(),
                "{} roof {id} at {p:?}",
                map.name
            );
        }
    }
}

#[test]
fn crossing_edges_follow_each_highway_even_on_diagonals() {
    use glam::Vec2;
    let mut overwide = 0;
    // Count each highway that crosses water. Cinder Airport retains five
    // crossings after the central canal reaches gave way to the airport.
    let crossing_roads: [usize; COUNT] = [3, 5, 2, 2, 4];
    for (id, expected) in crossing_roads.into_iter().enumerate() {
        let mut inspected = 0;
        let map = get(id);
        for &[a, b] in &map.roads {
            let [a, b] = [a, b].map(Vec2::from);
            let across = (b - a).normalize().perp();
            let mut wet = 0;
            let n = (a.distance(b) / 18.).ceil() as usize;
            for i in 0..=n {
                let p = a.lerp(b, i as f32 / n as f32);
                if map.shore(p.into()) > -38. {
                    continue;
                }
                // Exclude junctions, where the second deck can legitimately
                // support a point outside the first one's edge.
                if map
                    .roads
                    .iter()
                    .filter(|&&road| offset(p.into(), road) < 35.)
                    .count()
                    != 1
                {
                    continue;
                }
                for side in [-1., 1.] {
                    let q = |d: f32| (p + across * (side * d)).to_array();
                    let from = q(12.);
                    let to = (Vec2::from(from) + (b - a) / n as f32).to_array();
                    assert!(map.ground(from), "missing shoulder on {} at {p}", map.name);
                    if i < n {
                        assert!(
                            map.segment_open(from, to) && map.segment_open(to, from),
                            "shoulder blocked on {} at {p}",
                            map.name
                        );
                    }
                    if map.ground(q(16.)) {
                        overwide += 1;
                    }
                    wet += 1;
                }
            }
            if wet > 0 {
                inspected += 1;
            }
        }
        assert_eq!(inspected, expected, "crossing roads on {}", map.name);
    }
    assert_eq!(
        overwide, 0,
        "points outside the shoulders still count as dry land"
    );
}

#[test]
fn cinder_airport_has_an_open_level_runway_and_an_accessible_apron() {
    assert_eq!(get(1).name, "Cinder Airport");
    let ward = get(1);
    let west = [-2040., 2000.];
    let east = [2040., 2000.];
    assert!(ward.segment_open(west, east));
    assert!(ward.clear_sight(west, east));
    for z in [1710., 1958., 2000., 2042.] {
        for i in -20..=20 {
            let p = [i as f32 * 100., z];
            assert!(ward.walkable(p), "obstruction on airfield at {p:?}");
            assert_eq!(ward.height(p), ward.height(west), "grade at {p:?}");
            assert_eq!(ward.cover(p), 0., "woodland at {p:?}");
        }
    }
    let airfield = ward.zones.iter().find(|z| z.name == "Airfield").unwrap();
    assert!(ward.walkable(airfield.pos));
    assert!(ward.paved([0., 2000.]));
    assert!(ward.paved([0., 1710.]));
    assert!(ward.paved([700., 1500.]));
    assert!(ward.paved([985., 2150.]));
    for [a, b] in airfield::taxiways() {
        assert!(ward.segment_open(a, b), "blocked access at {a:?} to {b:?}");
    }
    assert!(!ward.paved([0., 1850.]));
}

#[test]
fn pit_traffic_can_reach_the_factory_belt_without_the_central_highway() {
    let map = get(2);
    for sign in [-1., 1.] {
        for point in [[-2800., -3600.], [-2800., -2000.]] {
            let p = point.map(|n| n * sign);
            assert!(map.paved(p) && map.walkable(p), "missing rim road at {p:?}");
        }
    }
}

#[test]
fn both_iron_basin_flanks_outscore_the_factory_belt_together() {
    let map = get(2);
    let points = |name| {
        map.zones
            .iter()
            .find(|zone| zone.name == name)
            .unwrap()
            .points
    };
    assert_eq!(map.zones.iter().map(|zone| zone.points).sum::<u32>(), 16);
    assert_eq!(points("North Pit"), points("South Pit"));
    assert!(points("North Pit") + points("South Pit") > points("Smelter") + points("Refinery"));
}
