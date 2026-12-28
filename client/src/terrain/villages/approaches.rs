//! Collection points along rural avenues. Distances in a lay-by are
//! scenery metres, with the gate at the nearest point on the street.
use super::*;

#[test]
fn grain_deliveries_have_distinct_shelters_on_each_approach() {
    let board = Board::new(0);
    let u = board.scale.recip();
    for through in [false, true] {
        let mut profiles = std::collections::HashSet::new();
        for key in 0..4 {
            let yard = Collection {
                gate: Vec2::ZERO,
                along: Vec2::X * u,
                across: Vec2::Y * u,
                key,
                through,
                crop: Settlement::Grain,
            };
            let mut rack = [0; 5];
            let mut land = Batch::default();
            yard.draw(&board, &mut land);
            for [x, y, z] in land.points {
                let h = (y - board.surface(vec2(x, z))) / u;
                let (along, across) = if through {
                    (x / u + 20., z / u - 67.)
                } else {
                    (z / u - 52., x / u + 35.)
                };
                if across.abs() < 12. && along.abs() < 22. {
                    let i = ((along + 22.) / 9.) as usize;
                    rack[i] = rack[i].max(h.round() as i32);
                }
            }
            profiles.insert(rack);
        }
        assert_eq!(profiles.len(), 4, "{profiles:?}");
    }
}

#[test]
fn farm_tracks_include_both_pull_throughs_and_single_loading_bays() {
    let board = Board::new(0);
    let u = board.scale.recip();
    for crop in [Settlement::Grain, Settlement::Orchard, Settlement::Dairy] {
        for key in 0usize..8 {
            let yard = Collection {
                gate: Vec2::ZERO,
                along: Vec2::X * u,
                across: Vec2::Y * u,
                key,
                through: key.is_multiple_of(2),
                crop,
            };
            let mut land = Batch::default();
            yard.draw(&board, &mut land);
            // The street edge should show either one drive or two separate
            // tracks with a grassy island between their mouths.
            let mut entrances = Vec::new();
            for [x, y, z] in land.points {
                let height = (y - board.surface(vec2(x, z))) * board.scale;
                let (x, z) = (x * board.scale, z * board.scale);
                assert!(x.abs() <= 56. && (7.99..=100.).contains(&z));
                if z < 8.01 {
                    entrances.push(x);
                }
                if (0.8..6.).contains(&height) {
                    let p = vec2(x, z);
                    for &[a, b] in yard.drive().array_windows() {
                        let a = Vec2::from(a);
                        let d = Vec2::from(b) - a;
                        let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
                        assert!(
                            p.distance(a + t * d) >= 6.,
                            "blocked drive at {p} in {crop:?}"
                        );
                    }
                }
            }
            entrances.sort_by(f32::total_cmp);
            assert!(!entrances.is_empty());
            let split = entrances.array_windows().any(|[a, b]| b - a > 18.);
            assert_eq!(split, yard.through, "incorrect access for {crop:?}");
        }
    }
}

#[test]
fn farm_entrances_have_collection_points_clear_of_the_travel_lane() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut serving = 0;
        for (n, site) in board.map.buildings.iter().enumerate() {
            if !site.settlement.is_farm() {
                continue;
            }
            let mut geo = Geometry::default();
            board.collection_points(&mut geo, n, &board.layout(n));
            serving += usize::from(!geo.land.points.is_empty());
            for p in geo.land.points {
                let p = Vec3::from(p).xz();
                assert!(p.is_finite() && board.shore(p) > 0.);
                assert!(board.map.structure_at(board.pos(p)).is_none());
            }
        }
        assert!(serving > 0, "missing farm approaches on {}", board.map.name);
    }
}

struct Collection {
    gate: Vec2,
    along: Vec2,
    across: Vec2,
    key: usize,
    through: bool,
    crop: Settlement,
}

impl Collection {
    fn at(&self, along: f32, across: f32) -> Vec2 {
        self.gate + self.along * along + self.across * across
    }

    // Centre lines in the gate's frame. A milk tanker needs a deeper
    // turn around the pen than a wagon passing the grain store.
    fn drive(&self) -> &'static [[f32; 2]] {
        match (self.crop, self.through) {
            (Settlement::Dairy, true) => &[
                [-24., 8.],
                [-24., 56.],
                [-21., 69.],
                [-12., 77.],
                [0., 80.],
                [22., 80.],
                [34., 74.],
                [40., 60.],
                [40., 8.],
            ],
            (Settlement::Dairy, false) => &[
                [-30., 8.],
                [-30., 38.],
                [-25., 55.],
                [-15., 67.],
                [0., 72.],
                [32., 72.],
            ],
            (Settlement::Orchard, true) => &[
                [-35., 8.],
                [-35., 31.],
                [-29., 49.],
                [-17., 59.],
                [-4., 62.],
                [18., 62.],
                [29., 56.],
                [34., 44.],
                [34., 8.],
            ],
            (Settlement::Orchard, false) => &[
                [22., 8.],
                [22., 24.],
                [16., 40.],
                [3., 53.],
                [-12., 60.],
                [-36., 60.],
            ],
            (_, true) => &[
                [-40., 8.],
                [-40., 16.],
                [-33., 30.],
                [-20., 39.],
                [0., 42.],
                [19., 42.],
                [31., 36.],
                [39., 22.],
                [39., 8.],
            ],
            (_, false) => &[
                [-14., 8.],
                [-14., 27.],
                [-9., 45.],
                [0., 58.],
                [14., 65.],
                [37., 65.],
            ],
        }
    }

    fn tracks(&self, board: &Board, land: &mut Batch, earth: u32) {
        let path = self.drive();
        // Join the verges and both ruts on the same mitre at each bend.
        let section = |i: usize| {
            let p = Vec2::from(path[i]);
            let a = (p - Vec2::from(path[i.saturating_sub(1)])).normalize_or_zero();
            let b = (Vec2::from(path[(i + 1).min(path.len() - 1)]) - p).normalize_or_zero();
            let cross = (a + b).perp() / (1. + a.dot(b));
            move |dx: f32| {
                let q = p + cross * dx;
                self.at(q.x, q.y)
            }
        };
        let rut = tint(earth, 0.76);
        for i in 1..path.len() {
            let a = section(i - 1);
            let b = section(i);
            for (l, r, h, c) in [
                (-6., 6., 0.57, tint(earth, 1.12)),
                (-3.6, -2., 0.61, rut),
                (2., 3.6, 0.61, rut),
            ] {
                if self.through || i + 1 < path.len() {
                    board.drape(land, [a(l), a(r), b(r), b(l)], h, c);
                    continue;
                }
                // At a dead end a wagon leaves two different lengths of
                // tyre polish. Thin both ruts into the local soil.
                let last = b(0.);
                let start = land.points.len();
                let length = a(0.).distance(last);
                let trim = if l > 0. {
                    0.16
                } else if r < 0. {
                    0.07
                } else {
                    0.
                };
                let end = |x| b(x * 0.66).lerp(a(x * 0.66), trim);
                board.drape_surface([a(l), a(r), end(r), end(l)], h, |tri| {
                    let shade = tri.map(|p| {
                        let t = blend((p.xz().distance(last) / length - trim) * 1.5);
                        mix(board.rim_colour(p.xz()), c, t)
                    });
                    land.colored_tri(tri[0], tri[1], tri[2], shade);
                });
                land.gravel(start, board.id);
            }
        }
    }

    fn draw(&self, board: &Board, land: &mut Batch) {
        let u = board.scale.recip();
        let at = |x, z| self.at(x, z);
        let point_at = |x, z, h: f32| {
            let p = at(x, z);
            point(p, board.surface(p) + h * u)
        };
        let earth = [0x9d865c, 0x877164, 0x996342, 0x414a52, 0x867357][board.id];
        self.tracks(board, land, earth);
        let pad = |land: &mut Batch, x, z, w, d, colour| {
            board.drape(
                land,
                [at(x, z), at(x + w, z), at(x + w, z + d), at(x, z + d)],
                0.50,
                colour,
            );
        };
        // Use the local axes even on the slanting stretches of avenue.
        let plank = |land: &mut Batch, [x, z, y]: [f32; 3], [w, d, h]: [f32; 3], ink| {
            let centre = point_at(x, z, y) * water::METRES;
            let span = point(self.along * (w * water::METRES * 0.5), 0.);
            let s = water::METRES * u;
            industry::beam(land, centre - span, centre + span, d * s, h * s, ink);
        };
        let tree = |land: &mut Batch, x, z| {
            let seed = woods::pattern(ivec2(x as i32 ^ self.key as i32, z as i32));
            board.street_tree(land, at(x, z), 11. + woods::byte(seed, 1) * 5.);
        };
        let leaves = if board.id == 3 {
            0x657b7d
        } else {
            board.paint.pine[1]
        };
        let livery = [0xb85231, 0x41817a, 0xbd752f, 0xc64932, 0x465e74][board.id];
        let trim = mix(
            livery,
            [0x93442c, 0x486759, 0x797d84, 0x47657b][self.key % 4],
            0.65,
        );

        match self.crop {
            Settlement::Dairy => {
                // Tanker stands alongside the vats. A narrowing race takes
                // stock out of the pen to a separate opening at the street.
                let end = if self.through { 27. } else { 42. };
                pad(land, -15., 24., 20., 37., tint(earth, 1.17));
                pad(land, 7., 26., end - 7., 32., tint(earth, 0.81));
                for z in [33., 50.] {
                    let base = point_at(-5., z, -1.);
                    land.taper(base, 6.1 * u, 6.1 * u, 11. * u, 8, 0x9baeb2);
                    land.taper(
                        base + Vec3::Y * 10. * u,
                        6.3 * u,
                        2. * u,
                        2.7 * u,
                        8,
                        0x486568,
                    );
                }
                plank(land, [-5., 41.5, 7.], [1.3, 7., 1.3], IRON);
                for [x, z, a, b] in [
                    [6., 26., 6., 58.],
                    [6., 58., end, 58.],
                    [end, 58., end, 26.],
                    [end, 26., 20., 26.],
                    [20., 26., 16., 15.],
                    [6., 26., 10., 15.],
                    [6., 43., end - 8., 43.],
                ] {
                    board.wall(land, at(x, z), at(a, b));
                }
                for x in [10., 16.] {
                    plank(land, [x, 15., 3.], [1.6, 1.6, 7.], IRON);
                    plank(land, [x, 15., 6.7], [2., 2., 1.], 0xe1c78f);
                }
                plank(land, [13., 15., 4.], [5., 1., 2.], trim);
                plank(land, [end - 4., 50., 1.5], [4., 10., 3.], STONE);
                plank(land, [end - 4., 50., 3.1], [3., 9., 0.5], 0x476877);
                for (x, z) in [
                    (-46., 23.),
                    (-45., 41.),
                    (-42., 61.),
                    (-34., 79.),
                    (-23., 91.),
                ] {
                    tree(land, x, z);
                }
                if !self.through {
                    tree(land, 42., 85.);
                    tree(land, 28., 91.);
                }
            }
            Settlement::Orchard => {
                let x = if self.through { -16. } else { -40. };
                pad(land, x, 23., 33., 25., tint(earth, 0.91));
                board.wall(land, at(x, 20.), at(x + 33., 20.));
                // Fruit bins beside the packing bench. Leave gaps in the
                // stacks where the day's load has already been collected.
                for i in 0..4 {
                    for j in 0..2 {
                        let seed = woods::pattern(ivec2(self.key as i32, 2 * i + j));
                        if seed.is_multiple_of(4) {
                            continue;
                        }
                        let dx = x + 4. + 8. * i as f32;
                        let z = 28. + 9. * j as f32;
                        plank(land, [dx, z, 2.], [7., 7., 3.8], 0x84583c);
                        let fruit = [0xb65834, 0xb39c54, 0x6b823b][seed as usize % 3];
                        plank(land, [dx, z, 4.], [6., 6., 0.65], fruit);
                    }
                }
                plank(land, [x + 10., 45., 1.7], [17., 3., 3.4], trim);
                // A short trailer waiting broadside at the empty end.
                if !self.through {
                    pad(land, 28., 28., 17., 39., earth);
                    for z in [40., 50.] {
                        plank(land, [36., z, 1.7], [6.9, 2., 2.5], IRON);
                    }
                    plank(land, [36., 45., 3.3], [6.5, 17., 2.1], trim);
                    plank(land, [36., 44., 5.], [5.7, 12., 1.5], 0xc0a37e);
                    plank(land, [36., 56., 2.3], [1.2, 6., 1.], IRON);
                }
                for row in 0..2 {
                    let z = 76. + 16. * row as f32;
                    let start = -43. + 9. * row as f32;
                    pad(land, start - 4., z - 3., 80., 6., leaves);
                    for i in 0..5 {
                        if (self.key + i + 3 * row).is_multiple_of(7) {
                            continue;
                        }
                        let p = at(start + i as f32 * 18., z);
                        let seed = woods::pattern((p * board.scale).round().as_ivec2());
                        let radius = (4.2 + 1.8 * woods::byte(seed, 1)) * u;
                        let leaf = mix(leaves, 0x899645, 0.15 + 0.44 * woods::byte(seed, 2));
                        board.plant_tree(land, p, radius * 1.6, radius, leaf, Species::Apple);
                    }
                }
            }
            _ => {
                // A shallow wagon pass serves a crosswise threshing floor.
                // On the narrower drive the hay rack hugs the left verge.
                let (x, z, w, d) = if self.through {
                    (-20., 67., 39., 23.)
                } else {
                    (-35., 52., 18., 46.)
                };
                pad(
                    land,
                    x - w / 2. - 3.,
                    z - d / 2. - 3.,
                    w + 6.,
                    d + 6.,
                    tint(earth, 0.86),
                );
                let style = self.key % 4;
                let rack = |offset| {
                    if self.through {
                        (x + offset, z)
                    } else {
                        (x, z + offset)
                    }
                };
                if style == 2 {
                    // Bulk grain leaves in a tanker. Three squat hoppers
                    // share the pad normally used for the hay rack.
                    for offset in [-12., 0., 12.] {
                        let (a, b) = rack(offset);
                        let base = point_at(a, b, -1.);
                        land.taper(base, 5.4 * u, 5.4 * u, 10. * u, 10, 0x8f9996);
                        land.taper(base + Vec3::Y * 10. * u, 5.7 * u, 1.3 * u, 3. * u, 10, trim);
                        land.taper(base + Vec3::Y * 13. * u, 1.3 * u, 1.3 * u, 1. * u, 8, IRON);
                    }
                } else {
                    for j in 0..4 {
                        let offset = j as f32 * 9. - 13.5;
                        let (a, b) = rack(offset);
                        plank(land, [a, b, 2.], [7.5, 7.5, 4.], 0xa77743);
                        if !(self.key + j).is_multiple_of(3) {
                            plank(land, [a, b, 5.5], [7., 7., 3.2], 0xc8a455);
                        }
                    }
                    if style != 1 {
                        // Full length threshing roof or a shorter lean-to
                        // leaving the last two stacks open to the sky.
                        let (cx, cz) = rack(if style == 3 { -9. } else { 0. });
                        let (w, d) = match (self.through, style) {
                            (true, 3) => (19., d),
                            (false, 3) => (w, 21.),
                            _ => (w, d),
                        };
                        let roof = point_at(cx, cz, 9.5);
                        let (mut axis, cross) = if self.through {
                            (self.along * w * 0.5, self.across * d * 0.5)
                        } else {
                            (self.across * d * 0.5, self.along * w * 0.5)
                        };
                        if axis.perp_dot(cross) < 0. {
                            axis = -axis;
                        }
                        let axis = point(axis, 0.);
                        let cross = point(cross, 0.);
                        let ridge = roof + Vec3::Y * 4.5 * u;
                        for s in [-1., 1.] {
                            for t in [-1., 1.] {
                                let a = cx + s * (w * 0.5 - 1.);
                                let b = cz + t * (d * 0.5 - 1.);
                                let h = (roof.y - board.surface(at(a, b))) / u;
                                plank(land, [a, b, h * 0.5], [1., 1., h + 1.], IRON);
                            }
                            let edge = roof + cross * s;
                            let run = axis * s;
                            land.gradient(
                                edge - run,
                                edge + run,
                                ridge + run,
                                ridge - run,
                                tint(trim, 0.71),
                                tint(trim, 1.35),
                            );
                            land.tri(
                                roof + run + cross * s,
                                roof + run - cross * s,
                                ridge + run,
                                0x775443,
                            );
                        }
                    }
                }
                let (bx, bz) = if self.through { (10., 59.) } else { (10., 27.) };
                if style == 1 || style == 2 {
                    // Wrapped pallets grouped along the outside edge of the turn.
                    for i in 0..3 {
                        let x = bx + i as f32 * 11.;
                        let z = bz + if i == 2 { 2. } else { 7. };
                        let h = if i == 1 { 6. } else { 3.7 };
                        plank(land, [x, z, h * 0.5], [8., 12., h], 0x856343);
                        plank(land, [x, z, h], [8.4, 12.4, 0.8], trim);
                        for dx in [-2.6, 2.6] {
                            plank(land, [x + dx, z, h + 0.48], [0.6, 12.5, 0.22], 0xbfb496);
                        }
                    }
                } else {
                    for i in 0..if style == 3 { 2 } else { 4 } {
                        for j in 0..2 {
                            let seed = woods::pattern(ivec2(self.key as i32, i * 2 + j));
                            if seed.is_multiple_of(4) {
                                continue;
                            }
                            let p = point_at(
                                bx + i as f32 * 10.,
                                bz + j as f32 * 11. + woods::byte(seed, 2) * 2.,
                                0.,
                            );
                            land.taper(
                                p,
                                3.8 * u,
                                3.8 * u,
                                if seed.is_multiple_of(3) { 7. } else { 4. } * u,
                                7,
                                0xc8a455,
                            );
                        }
                    }
                }
                if style != 2 {
                    board.hay_cart(land, at(bx + 9., bz + 23.), self.along.normalize());
                }
                if self.through {
                    board.wall(land, at(-23., 18.), at(9., 18.));
                    tree(land, 21., 19.);
                    tree(land, -45., 37.);
                } else {
                    board.wall(land, at(-4., 20.), at(22., 17.));
                    tree(land, -39., 17.);
                    tree(land, 42., 48.);
                }
                for (a, b) in [(-41., 88.), (-25., 92.), (-10., 91.), (35., 89.)] {
                    tree(land, a, b);
                }
            }
        }
    }
}

impl Board {
    pub(super) fn collection_points(
        &self,
        geo: &mut Geometry,
        id: usize,
        layout: &maps::districts::Layout,
    ) {
        self.collection_sites(id, layout, Some(&mut geo.land));
    }

    // The permanent paddocks need the same drive and hedge footprints
    // as the village mesh. Reserve them even if that mesh is later ruined.
    pub(in crate::terrain) fn collection_sites(
        &self,
        id: usize,
        layout: &maps::districts::Layout,
        mut land: Option<&mut Batch>,
    ) -> Vec<Rect> {
        let site = &self.map.buildings[id];
        let u = self.scale.recip();
        let streets = &self.map.town_streets[id];
        let mut occupied = Vec::new();
        for block in layout.blocks.iter().chain(&layout.suburbs) {
            occupied.push(super::super::estate::envelope(
                block.edge.map(|p| p * self.scale),
            ));
        }
        for farm in self.farmyards(id) {
            occupied.push(Rect::from_center_size(
                farm.centre,
                vec2(117., 90.) * farm.scale,
            ));
        }
        let existing = occupied.len();
        let [a, b] = streets.cross;
        let mut through = (id + self.id).is_multiple_of(2);
        let [c, d, e, f, g, h, i, j] = streets.avenue;
        let mut approach = (id + self.id) % 4;
        for (index, route) in [
            [a, f, f, f, f],
            [b, f, f, f, f],
            [c, d, e, f, f],
            [j, i, h, g, f],
        ]
        .into_iter()
        .enumerate()
        {
            let length = route
                .array_windows::<2>()
                .map(|[l, r]| l.distance(*r))
                .sum::<f32>();
            let key = woods::pattern(ivec2(id as i32, index as i32 + 53 * self.id as i32)) as usize;
            // Search the middle third of this approach, following its
            // actual bends. Leave every occupied block and railway intact.
            'placed: for distance in [0.38, 0.28, 0.48, 0.17, 0.57] {
                let mut rest = distance * length;
                for &[l, r] in route.array_windows::<2>() {
                    let span = l.distance(r);
                    if span < 120. * u || rest > span {
                        rest -= span;
                        continue;
                    }
                    let tangent = (r - l) / span;
                    let offset = rest.clamp(60. * u, span - 60. * u);
                    let gate = l + tangent * offset;
                    for sign in [-1., 1.] {
                        let across =
                            tangent.perp() * sign * if key.is_multiple_of(2) { 1. } else { -1. };
                        let yard = Collection {
                            gate,
                            along: tangent * u * if key & 4 == 0 { 1. } else { -1. },
                            across: across * u,
                            // Advance only on success so a skipped entrance
                            // doesn't duplicate another collection point.
                            key: (key & !3) | approach,
                            through,
                            crop: site.settlement,
                        };
                        let bounds = super::super::estate::envelope(
                            [(-56., 10.), (-56., 100.), (56., 100.), (56., 10.)]
                                .map(|(x, z)| yard.at(x, z) * self.scale),
                        );
                        if occupied.iter().any(|a| a.intersect(bounds).area() > 0.)
                            || self.rail_intersects(bounds, 8.)
                        {
                            continue;
                        }
                        let clear = (-6..=6).all(|col| {
                            (1..=10).all(|row| {
                                let p = yard.at(col as f32 * 9., row as f32 * 10.);
                                self.shore(p) > 12. * u
                                    && self.distance_to_road(p) > 40. * u
                                    && self.map.structure_at(self.pos(p)).is_none()
                            })
                        });
                        if !clear {
                            continue;
                        }
                        occupied.push(bounds);
                        if let Some(mesh) = land.as_deref_mut() {
                            yard.draw(self, mesh);
                        }
                        approach = (approach + 1) % 4;
                        through = !through;
                        // A small orchard or stock hedge opposite the gate.
                        // Keep the headland open to turning farm vehicles.
                        for side in [-1_f32, 1.] {
                            for row in 0..=usize::from(site.settlement == Settlement::Orchard) {
                                for n in 0..5 {
                                    let x = side * (22. + n as f32 * 18.);
                                    if (x.abs() + 9.) * u > offset.min(span - offset) {
                                        continue;
                                    }
                                    let q = yard.at(x, -31. - row as f32 * 20.);
                                    let zone =
                                        Rect::from_center_size(q * self.scale, Vec2::splat(16.));
                                    if occupied
                                        .iter()
                                        .any(|other| other.intersect(zone).area() > 0.)
                                        || self.rail_intersects(zone, 8.)
                                        || self.shore(q) < 16. * u
                                        || self.distance_to_road(q) < 45. * u
                                        || !self.map.walkable(self.pos(q))
                                    {
                                        continue;
                                    }
                                    occupied.push(zone);
                                    let Some(mesh) = land.as_deref_mut() else {
                                        continue;
                                    };
                                    self.street_tree(mesh, q, 10. + ((key + n) % 5) as f32);
                                    let start = q - yard.along * 8.;
                                    let end = q + yard.along * 8.;
                                    let w = yard.across * 2.;
                                    self.drape(
                                        mesh,
                                        [start - w, start + w, end + w, end - w],
                                        0.71,
                                        self.paint.pine[1],
                                    );
                                }
                            }
                        }
                        break 'placed;
                    }
                    break;
                }
            }
        }
        occupied.drain(..existing);
        occupied
    }
}

impl Board {
    // Weather the ground immediately outside the blocks. Shared walls and
    // the service lanes between two lots stay free of snow banks.
    pub(in crate::terrain) fn settlement_edge(
        &self,
        land: &mut Batch,
        blocks: &[maps::districts::Block],
    ) {
        let u = self.scale.recip();
        let start = land.points.len();
        for block in blocks {
            for edge in 0..4 {
                let a = block.edge[edge];
                let b = block.edge[(edge + 1) % 4];
                let along = (b - a).normalize();
                let outward = along.perp();
                let outside = a.midpoint(b) + outward * (14. * u);
                if blocks
                    .iter()
                    .any(|lot| (outside - lot.centre).abs().cmplt(lot.size * 0.5).all())
                {
                    continue;
                }
                let n = (a.distance(b) / (19. * u)).ceil() as usize;
                let section = |i: usize| {
                    let t = i as f32 / n as f32;
                    let p = a.lerp(b, t);
                    let key = woods::pattern((p * self.scale).round().as_ivec2());
                    let wind = woods::byte(key, 0);
                    let depth = (28. + wind * 19.) * blend(4. * t.min(1. - t));
                    let end = p + outward * depth * u;
                    (p, end, wind)
                };
                let mut prev = section(0);
                for i in 1..=n {
                    let (p, end, ice) = prev;
                    let next = section(i);
                    let (q, tip, snow) = next;
                    prev = next;
                    // Keep the feathered lip below all streets and yards.
                    self.drape_surface([p, end, tip, q], 0.115, |tri| {
                        if tri.iter().any(|v| self.shore(v.xz()) <= 0.08) {
                            return;
                        }
                        let colors = tri.map(|v| {
                            let offset = v.xz() - p;
                            let t = (offset.dot(along) / p.distance(q)).clamp(0., 1.);
                            let width = end.lerp(tip, t) - p.lerp(q, t);
                            let f = offset.dot(outward) / width.length().max(u);
                            let turf = self.rim_colour(v.xz());
                            let cover = (0.06 + 0.18 * (ice + (snow - ice) * t)) * (1. - blend(f));
                            let dye = [0x626c3e, 0x6f764c, 0x9e693b, 0xa0adb6, 0x736c42][self.id];
                            mix(turf, dye, cover)
                        });
                        let normals = tri.map(|v| {
                            let g = self.gradient(v.xz());
                            vec3(-g.x, 1., -g.y).normalize()
                        });
                        land.shaded_tri(tri, colors, normals);
                    });
                }
            }
        }
        land.pasture(start);
    }
}

#[test]
fn winter_lots_fade_into_the_fields_without_covering_the_street() {
    let board = Board::new(3);
    for (id, site) in board.map.buildings.iter().enumerate() {
        let layout = board.layout(id);
        let mut land = Batch::default();
        board.settlement_edge(&mut land, &layout.blocks);
        assert!(!land.points.is_empty(), "no edge at {}", site.name);
        for (&[x, y, z], colour) in land.points.iter().zip(&land.colors) {
            let p = vec2(x, z);
            let turf = ((board.rim_colour(p) >> 8) & 255) as u8;
            let background = Color::srgb_u8(0, turf, 0).to_linear().green;
            assert!((colour[1] - background).abs() < 0.24, "white fringe at {p}");
            let h = (y - board.surface(p)) * board.scale;
            assert!((0.10..0.13).contains(&h));
            assert!(board.shore(p) > 0.08);
        }
    }
}

#[test]
fn turnout_tracks_fade_into_the_yard_beyond_the_last_bend() {
    let board = Board::new(0);
    let u = board.scale.recip();
    for crop in [Settlement::Grain, Settlement::Dairy, Settlement::Orchard] {
        let mut land = Batch::default();
        let yard = Collection {
            gate: Vec2::ZERO,
            along: Vec2::X * u,
            across: Vec2::Y * u,
            key: 0,
            through: false,
            crop,
        };
        yard.tracks(&board, &mut land, 0xbfa447);
        let [x, y] = *yard.drive().last().unwrap();
        let p = yard.at(x, y);
        assert!(
            land.points
                .as_chunks::<3>()
                .0
                .iter()
                .zip(land.colors.as_chunks::<3>().0)
                .any(|(tri, c)| {
                    tri.iter()
                        .any(|q| Vec3::from(*q).xz().distance(p) < 6.5 * u)
                        && (c[0] != c[1] || c[1] != c[2])
                }),
            "abrupt turn-in at {p:?}"
        );
    }
}
