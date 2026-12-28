//! Waiting lanes at the ticket office and the sheltered concourse opposite it.
use super::*;

const IRON: u32 = 0x35404b;
const SNOW: u32 = 0xdaeaec;
const RED: u32 = 0xa54632;
const TEAL: u32 = 0x387478;

// The apron sits above the road shoulder. Paint on the finished slab,
// inside the two access drives and short of the diagonal feeder road.
pub(super) fn marshalling(art: &mut Inlay<'_>) {
    for (z, left, right, depth) in [(-767., -2134., -1912., 22.), (-834., -2105., -1882., 19.)] {
        let a = vec2(left, z);
        let b = vec2(right, z);
        art.strip(a, b, depth, 0.156, 0x464e57);
        for side in [-1., 1.] {
            let edge = Vec2::Y * (depth * 0.5 - 0.45) * side;
            art.strip(a + edge, b + edge, 0.85, 0.17, SALT);
        }
    }
    // Two queues, with a staggered stop bar and a striped island at the gate.
    for (z, end) in [(-772., -1961.), (-762., -1977.)] {
        for offset in [-1.6, 1.6] {
            art.strip(
                vec2(-2118., z + offset),
                vec2(end + 20., z + offset),
                1.08,
                0.164,
                0x323840,
            );
        }
        art.rect(vec2(end, z), vec2(2., 8.7), 0.173, OCHRE);
        for i in 0..4 {
            let x = end + 4. + 4. * i as f32;
            art.strip(vec2(x, z - 3.), vec2(x + 3., z + 3.), 1.1, 0.17, SALT);
        }
    }
    for i in 0..17 {
        let a = vec2(-2127. + i as f32 * 12., -767.);
        art.strip(a, a + vec2(7., 0.), 0.64, 0.168, OCHRE);
    }

    // Angled bays for the morning coaches. Gaps in the facing pavement
    // connect the doors to the concourse.
    for i in 0..10 {
        let a = vec2(-2099. + i as f32 * 22., -826.);
        let b = a + vec2(9., -15.);
        art.strip(a, b, 0.76, 0.17, SALT);
        art.strip(b, b + vec2(11., 0.), 0.95, 0.17, OCHRE);
        for offset in [4., 8.] {
            let shift = vec2(offset, 0.);
            art.strip(a + shift, b + shift, 1.15, 0.165, 0x303942);
        }
    }
}

pub(in crate::terrain::regions) fn ferry(board: &Board, geo: &mut Geometry) {
    let u = METRES.recip();
    let at = |x, z| {
        let p = vec2(x, z) * u;
        point(p, board.surface(p))
    };
    let land = &mut geo.land;
    // A row of glazed windbreaks with benches and enamel roof fascias.
    for (x, z, colour) in [
        (-2097., -848., TEAL),
        (-2079., -848., TEAL),
        (-2113., -752., RED),
        (-2061., -752., RED),
    ] {
        let start = land.points.len();
        let origin = at(x, z);
        let mut part =
            |offset: Vec3, size: Vec3, ink| land.block(origin + offset * u, size * u, ink);
        let rear = if z < -800. { -1. } else { 1. };
        part(vec3(0., 0., 0.), vec3(16., 1., 6.), IRON);
        part(vec3(0., 1.8, rear * 2.), vec3(13., 2.7, 0.35), 0x537182);
        part(vec3(0., 1., rear), vec3(11., 0.52, 1.36), TIMBER);
        for dx in [-6.4, 0., 6.4] {
            part(vec3(dx, 1.8, 1.9 * rear), vec3(0.5, 3.6, 0.55), IRON);
        }
        part(vec3(0., 3.46, 0.), vec3(14.8, 0.58, 5.), colour);
        part(vec3(-0.35, 3.8, 0.), vec3(13., 0.2, 3.2), SNOW);
        for dx in [-5., -1., 3.] {
            part(vec3(dx, 3.92, 0.), vec3(0.32, 0.14, 4.5), SHALE);
        }
        // Follow the platform grade so the uphill bench stays above the slab.
        for [x, y, z] in &mut land.points[start..] {
            *y += board.surface(vec2(*x, *z)) - origin.y;
        }
    }
    // Pairs of reflective bollards line the kerb, leaving room between
    // groups for passengers walking out from the ticket office.
    for x in [-2129., -2093., -2080., -2041., -2025., -2017., -1990.] {
        let p = at(x, -753.);
        land.block(p + Vec3::Y * 0.18 * u, vec3(6., 0.6, 1.4) * u, 0x8c8581);
        for dx in [-2., 2.] {
            let base = p + Vec3::X * dx * u;
            land.taper(base, 0.43 * u, 0.37 * u, 1.9 * u, 6, IRON);
            land.taper(
                base + Vec3::Y * 1.7 * u,
                0.41 * u,
                0.41 * u,
                0.37 * u,
                6,
                OCHRE,
            );
        }
    }
}

impl Board {
    pub(in crate::terrain) fn market_turn(
        &self,
        centre: Vec2,
        half: Vec2,
        side: f32,
    ) -> Option<Vec2> {
        let h = half * self.scale;
        (h.x >= 68. && h.y >= 41.).then_some(centre + Vec2::X * side * half.x * 0.57)
    }

    // A cleared strip follows the west wall to the fish sellers. Low
    // trestles and the firewood exchange stay outside both gate axes.
    pub(in crate::terrain) fn winter_square(&self, land: &mut Batch, centre: Vec2, half: Vec2) {
        let u = self.scale.recip();
        let h = half / u;
        if h.x < 68. || h.y < 41. {
            return;
        }
        let hand = if centre.x < 0. { 1. } else { -1. };
        let at = |x, z| centre + vec2(x * hand, z) * u;
        for (side, end) in [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)] {
            // Wood is unloaded from the side of the cart, alternating
            // the end of the row at which the cart pulls in.
            let x = h.x * side * 0.57
                + if side > 0. {
                    end * (0.12 * h.y).min(13.)
                } else {
                    0.
                };
            let z = h.y * end * 0.56;
            // The double stall takes the deliveries. Customers reach the
            // smaller fish counter by a diagonal walk through the snow.
            let foot = side < 0. && end > 0.;
            let p = at(if foot { x - 6. } else { x }, z);
            let pad = vec2(if foot { 8. } else { 14. }, 9.) * u;
            self.drape(
                land,
                [
                    p - pad,
                    p + vec2(-pad.x, pad.y),
                    p + pad,
                    p + vec2(pad.x, -pad.y),
                ],
                0.9,
                0x685e54,
            );
            if foot {
                self.winter_walk(land, at(x + 7., 2.), p - Vec2::Y * (8.5 * u));
            } else if end > 0. {
                // Fetch kindling from the inner walk. Only the big stacks
                // on the opposite side need a truck turning off the aisle.
                self.winter_walk(land, at(h.x * 0.38, h.y * 0.29), at(x - 9., z - 4.));
            } else if side < 0. {
                self.fish_turn(land, at(x - 5., -3.), at(x + 6., z + 7.));
            } else {
                let origin = self.market_turn(centre, half, side * hand).unwrap();
                self.ploughed_lane(land, origin + Vec2::Y * (4. * end * u), at(x, z - 6. * end));
            }
            if side > 0. {
                self.woodpile(land, p, if end < 0. { 3 } else { 1 });
                continue;
            }
            for i in 0..if end < 0. { 2 } else { 1 } {
                let origin = at(x - 6. + i as f32 * 12., z);
                let base = point(origin, self.surface(origin));
                let mut part = |offset: Vec3, size: Vec3, paint| {
                    land.block(base + offset * u, size * u, paint)
                };
                part(vec3(0., 1.4, 0.), vec3(10., 2.8, 6.), TIMBER);
                for dx in [-4., 4.] {
                    part(vec3(dx, 3., 0.), vec3(0.7, 6., 0.7), IRON);
                }
                for j in -2..=2 {
                    let cloth = if j % 2 != 0 {
                        0xe0cdaa
                    } else if i == 0 {
                        RED
                    } else {
                        TEAL
                    };
                    part(vec3(j as f32 * 2.2, 6., 0.), vec3(2.2, 1., 8.), cloth);
                }
                for dx in [-3., 0., 3.] {
                    part(vec3(dx, 1.6, -end * 5.5), vec3(2.7, 2.3, 3.), 0xad8559);
                    part(vec3(dx, 2.8, -end * 5.5), vec3(2.2, 0.3, 2.4), SALT);
                }
            }
        }
    }

    // A swept, compacted fan below the fish awnings. The tow vehicle
    // peels off the gate road and straightens alongside the crates.
    fn fish_turn(&self, land: &mut Batch, entry: Vec2, stop: Vec2) {
        let u = self.scale.recip();
        let elbow = vec2(stop.x, entry.y + (stop.y - entry.y) * 0.18);
        let section = |i: usize| {
            let t = i as f32 / 10.;
            let a = entry.lerp(elbow, t);
            let b = elbow.lerp(stop, t);
            let p = a.lerp(b, t);
            let normal = (b - a).normalize().perp() * u;
            let wear = blend(t * 3.7) * blend((1. - t) * 3.);
            let edge = 2.1 + 1.35 * wear;
            let at = |offset: f32, lift: f32| {
                let q = p + normal * offset;
                point(q, self.surface(q) + u * lift)
            };
            let ridge = blend((t - 0.18) * 4.) * wear;
            let cross = [-edge, -0.9, 1.5, edge].map(|w| at(w, 1.07));
            (
                cross,
                at(edge + 0.8, 0.83 + 1.48 * ridge),
                at(edge + 2.4, 0.55),
                wear,
            )
        };
        let mut last = section(0);
        for i in 1..=10 {
            let next = section(i);
            let (a, peak, foot, near) = last;
            let (b, top, end, far) = next;
            for (j, ink) in [0x89979f, 0x697886, 0x83909a].into_iter().enumerate() {
                land.gradient(
                    a[j],
                    a[j + 1],
                    b[j + 1],
                    b[j],
                    mix(0xa3afb4, ink, near),
                    mix(0xa3afb4, ink, far),
                );
            }
            land.gradient(b[3], a[3], peak, top, 0x8898a1, 0xd3e3ed);
            land.gradient(foot, end, top, peak, 0xabbcc4, 0xd3e3ed);
            last = next;
        }
    }

    fn woodpile(&self, land: &mut Batch, centre: Vec2, rows: usize) {
        let u = self.scale.recip();
        for i in 0..rows {
            let p = centre + Vec2::Y * (i as f32 - (rows - 1) as f32 * 0.5) * 5. * u;
            let base = point(p, self.surface(p));
            let length = 14. - 2. * i as f32;
            for z in [-1., 1.] {
                land.block(
                    base + vec3(0., 1.6, z) * u,
                    vec3(length, 3.6, 1.95) * u,
                    0x8f5736,
                );
                land.block(
                    base + vec3(0., 3.5, z) * u,
                    vec3(length - 1., 0.5, 1.7) * u,
                    0xc8935c,
                );
            }
            for side in [-1., 1.] {
                land.block(
                    base + vec3(side * length * 0.3, 2., 0.) * u,
                    vec3(0.72, 4., 4.2) * u,
                    IRON,
                );
            }
        }
    }

    pub(in crate::terrain) fn winter_stores(
        &self,
        land: &mut Batch,
        p: Vec2,
        lot: Vec2,
        plot: maps::districts::Plot,
    ) {
        let u = self.scale.recip();
        let hand = if plot.centre.x < p.x { 1. } else { -1. };
        let half = lot * 0.5 / u;
        let wall = (plot.centre.x - p.x).abs() / u;
        let extent = half.x + wall - plot.footprint.x * 0.5 / u;
        if extent < 31. || half.y < 34. {
            return;
        }
        // Adjacent surveyed plots differ by seven. Shift the delivery
        // point with the load so tracks do not mirror across the fence.
        let cargo = (plot.variant / 7) % 4;
        let inset = [20., 24., 17., 21.][cargo];
        let offset = [3., -2., 6., 0.][cargo];
        let q = vec2(
            p.x + hand * (half.x - inset) * u,
            plot.centre.y - offset * u,
        );
        let door = plot.centre + Vec2::X * hand * plot.footprint.x * 0.5;
        if cargo == 2 || cargo == 1 {
            self.winter_walk(land, door, q);
        } else {
            self.ploughed_lane(land, door, q);
        }
        // The outbuilding stands in the rear corner of some narrow lots.
        let back = p.y - lot.y * 0.5;
        let stack = q - Vec2::Y * 10. * u;
        if stack.y <= back + 22. * u || extent - inset < 8. {
            return;
        }
        let origin = point(stack, self.surface(stack));
        let at = |x, y, z| origin + vec3(x, y, z) * u;
        match cargo {
            0 => self.woodpile(land, stack, 1),
            1 => {
                // Sheet tied over a double stack awaiting the next thaw.
                self.woodpile(land, stack, 2);
                land.block(at(0., 4.25, 0.), vec3(14.6, 0.78, 10.4) * u, TEAL);
                for x in [-4., 4.] {
                    land.block(at(x, 4.68, 0.), vec3(0.6, 0.28, 10.55) * u, SALT);
                }
            }
            2 => {
                // Two oil drums on a timber spill tray.
                land.block(at(0., 0.67, 0.), vec3(14., 1.5, 7.6) * u, TIMBER);
                for x in [-3.3, 3.3] {
                    land.taper(at(x, 1.4, 0.), 2.9 * u, 2.9 * u, 3. * u, 8, 0x566875);
                    land.taper(at(x, 4.4, 0.), 3. * u, 2.2 * u, 0.68 * u, 8, SNOW);
                    land.taper(at(x, 5., 0.), 0.66 * u, 0.66 * u, 0.48 * u, 6, RED);
                }
            }
            _ => {
                // A farm sledge loaded nose first, with twin steel runners.
                for x in [-2.65, 2.65] {
                    land.block(at(x, 0.82, 0.), vec3(0.85, 1.6, 13.) * u, IRON);
                }
                land.block(at(0., 2., 0.), vec3(7., 1.2, 11.) * u, RED);
                for z in [-2., 2.] {
                    land.block(at(0., 3.52, z), vec3(5.6, 2., 3.6) * u, OCHRE);
                }
                land.block(at(0., 4.58, 0.), vec3(0.65, 0.26, 8.) * u, IRON);
            }
        }
    }
}

#[test]
fn winter_cottages_keep_different_loads_beside_the_kitchen_door() {
    let board = Board::new(3);
    let u = board.scale.recip();
    let mut loads = std::collections::HashSet::new();
    for variant in [3237, 3244, 3250, 3257] {
        let plot = maps::districts::Plot {
            centre: vec2(-15., 23.) * u,
            footprint: vec2(16., 22.) * u,
            height: 8. * u,
            kind: b'c',
            variant,
        };
        let mut land = Batch::default();
        board.winter_stores(&mut land, Vec2::ZERO, vec2(78., 118.) * u, plot);
        let mut profile = std::collections::BTreeSet::new();
        for [x, y, z] in land.points {
            let q = vec2(x, z);
            let h = (y - board.surface(q)) / u;
            if h >= 3.9 {
                assert!(h < 6. && q.abs().cmplt(vec2(39., 59.) * u).all());
                profile.insert([(x / u).round() as i32, (z / u).round() as i32]);
            }
        }
        assert!(!profile.is_empty());
        loads.insert(profile);
    }
    assert_eq!(loads.len(), 4);
}

#[test]
fn drift_pasture_has_stalls_and_firewood_outside_the_gate_paths() {
    let board = Board::new(3);
    let id = board
        .map
        .buildings
        .iter()
        .position(|site| site.name == "Drift Pasture")
        .unwrap();
    let layout = board.layout(id);
    let court = layout.blocks.iter().find(|b| b.kind == b'+').unwrap();
    let half = court.size * 0.5 - Vec2::splat(7. / board.scale);
    let mut land = Batch::default();
    board.winter_square(&mut land, court.centre, half);
    let mut sides = [false; 2];
    for [x, y, z] in land.points {
        let p = vec2(x, z);
        if (y - board.surface(p)) * board.scale > 3.9 {
            let d = (p - court.centre) * board.scale;
            assert!(d.x.abs() > 24. && d.y.abs() > 10., "blocked gate at {d}");
            assert!(
                d.abs().cmplt(half * board.scale - 10.).all(),
                "over wall at {d}"
            );
            sides[usize::from(d.x > 0.)] = true;
        }
    }
    assert_eq!(sides, [true; 2]);
}

#[test]
fn market_fish_stalls_share_one_loading_lane_and_a_footpath() {
    let board = Board::new(3);
    let u = board.scale.recip();
    let mut land = Batch::default();
    let centre = vec2(-240., 0.) * u;
    board.winter_square(&mut land, centre, vec2(96., 72.) * u);
    let mut footprints = false;
    let mut bank = false;
    for [x, y, z] in land.points {
        let q = vec2(x, z);
        let p = (q - centre) / u;
        if p.x > 0. || !(8.0..29.0).contains(&p.y.abs()) {
            continue;
        }
        let h = (y - board.surface(q)) / u;
        if p.y > 0. {
            assert!(h < 1.2, "plough ridge on footpath at {p}");
            footprints |= (h - 1.12).abs() < 0.003;
        } else {
            bank |= h > 1.2;
        }
    }
    assert!(footprints && bank);
}

#[test]
fn firewood_customers_take_the_inner_walk_without_crossing_the_cart_lane() {
    let board = Board::new(3);
    let u = board.scale.recip();
    let mut land = Batch::default();
    let centre = vec2(-240., 0.) * u;
    board.winter_square(&mut land, centre, vec2(96., 72.) * u);
    let mut steps = false;
    for [x, y, z] in land.points {
        let q = vec2(x, z);
        let p = (q - centre) / u;
        if p.x > 0. && (8.0..29.).contains(&p.y) {
            let height = (y - board.surface(q)) / u;
            assert!(height < 1.2, "second ploughed lane at {p}");
            steps |= (height - 1.12).abs() < 0.003;
        }
    }
    assert!(steps);
}
