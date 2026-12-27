//! Intake towers, spill gates and filtration works at the flat end of
//! each municipal basin. The shore itself comes from the shared terrain.
use super::*;
mod mains;

const STONE: u32 = 0x827e78;
const METAL: u32 = 0x40414a;
const COPPER: u32 = 0x497375;
const BRASS: u32 = 0xb89255;
const GLASS: u32 = 0x29323d;
const LAMP: u32 = 0xffad63;

pub(super) fn half_width(lake: &maps::Reservoir) -> f32 {
    if lake.metropolitan { 320. } else { 205. }
}

// Centre and half-spacing in scenery metres, shared with the water surface.
pub(super) fn intake_axis(lake: &maps::Reservoir, scale: f32) -> (Vec2, f32) {
    let dam = Vec2::from(lake.dam(scale));
    let dir = (dam.y - lake.centre(scale)[1]).signum();
    let (x, span) = if lake.metropolitan {
        (0., 138.)
    } else {
        (-98., 0.)
    };
    (dam + vec2(x, -172. * dir), span)
}

// Walk out from the tower towards the dam, whichever bank it occupies.
fn intake(land: &mut Batch, lights: &mut Batch, base: Vec3, dir: f32, u: f32) {
    let walk = |x, z, h| base + vec3(x, h, z * dir) * u;
    land.block(walk(0., 85., 12.5), vec3(9., 3., 170.) * u, STONE);
    for z in [40., 83., 126.] {
        land.taper(walk(0., z, -11.), 3.8 * u, 2.8 * u, 22.5 * u, 8, STONE);
        land.block(walk(0., z, 10.5), vec3(9., 2., 5.) * u, METAL);
        // Expansion plates over the pier bearings, between the stringers.
        land.block(walk(0., z, 14.), vec3(7., 0.2, 0.45) * u, 0x514d49);
    }
    for x in [-4., 4.] {
        land.block(walk(x, 85., 16.4), vec3(0.65, 0.65, 145.) * u, BRASS);
        land.block(walk(x, 85., 12.6), vec3(1.1, 3., 145.) * u, METAL);
        for i in 0..=10 {
            let z = 12.5 + i as f32 * 14.5;
            land.block(walk(x, z, 15.1), vec3(0.68, 2.4, 0.68) * u, METAL);
        }
    }
    // Steps over the parapet connect the service walk to the dam crest.
    land.block(walk(0., 163., 16.6), vec3(9., 0.7, 10.) * u, METAL);
    for i in 0..3 {
        let offset = 6. + 2. * i as f32;
        let rise = 2.2 - 0.72 * i as f32;
        for z in [163. - offset, 163. + offset] {
            land.block(walk(0., z, 14. + rise * 0.5), vec3(8., rise, 2.) * u, STONE);
        }
    }
    land.block(walk(0., 12., 18.), vec3(5., 8., 2.) * u, GLASS);
    land.block(walk(0., 13., 22.), vec3(7., 0.8, 4.) * u, COPPER);

    // A damp plinth at the waterline, corbelled gallery and copper eaves.
    let tower = |h| base + Vec3::Y * h * u;
    for (y, h, foot, top, colour) in [
        (-12., 6.3, 15., 14.25, 0x2b3a38),
        (-5.7, 1.7, 14.25, 14., 0x586058),
        (12., 1.4, 12.6, 12.5, 0x5a554f),
        (25., 4., 12., 17., METAL),
        (29., 1., 17., 17., 0xa1947f),
        (30., 9., 15., 15., 0x765846),
        (39., 1., 18., 18., 0x30343a),
        (40., 8., 18., 3., COPPER),
        (48., 2., 3.5, 3.5, METAL),
        (50., 1.4, 1.4, 1., BRASS),
        (51.4, 0.6, 1., 1.5, METAL),
        (54.2, 0.8, 1.5, 0.4, 0x375352),
    ] {
        land.taper(tower(y), foot * u, top * u, h * u, 12, colour);
    }
    lights.taper(tower(52.), 1.2 * u, 1.1 * u, 2.2 * u, 12, LAMP);
    let angle = std::f32::consts::TAU / 12.;
    let panel = |a, radius, half: f32, h| {
        let face = Vec2::from_angle(a);
        let mid = tower(h) + point(face, 0.) * (radius * u);
        let side = point(face.perp(), 0.) * (half * u);
        [mid - side, mid + side]
    };
    for i in 0..12 {
        // Raised standing seams run up the ridges, windows sit on the flats.
        let ridge = i as f32 * angle;
        let [a, b] = panel(ridge, 18., 0.34, 40.15);
        let [c, d] = panel(ridge, 3., 0.14, 48.15);
        land.gradient(a, c, d, b, 0x315354, 0x71938a);
        let face = ridge + angle * 0.5;
        // Carry the stain of the waterline a different way up each bay.
        let edge = |j: i32| point(Vec2::from_angle((j % 12) as f32 * angle), 0.) * u;
        let [left, right] = [edge(i), edge(i + 1)];
        let damp = tint(0x66645c, 0.9 + (i * 7 % 5) as f32 * 0.05);
        land.gradient(
            tower(-4.) + right * 13.5,
            tower(-4.) + left * 13.5,
            tower(25.) + left * 10.5,
            tower(25.) + right * 10.5,
            damp,
            STONE,
        );
        // The lower intakes follow the batter of the shaft. Shade the
        // heads under projecting lintels and the sills over the wet stone.
        if i % 2 == 0 {
            let [a, b] = panel(face, 13.2, 1.8, -4.);
            let [c, d] = panel(face, 11.9, 1.5, 9.);
            land.gradient(b, a, c, d, 0x364541, 0x21242a);
            let [a, b] = panel(face, 12.4, 2.3, 9.);
            let [c, d] = panel(face, 11.9, 2.3, 10.1);
            land.quad(a, c, d, b, 0xa19785);
        }
        let window = |mesh: &mut Batch, r, w, lo, hi, colour| {
            let [a, b] = panel(face, r, w, lo);
            let [c, d] = panel(face, r, w, hi);
            mesh.quad(a, c, d, b, colour);
        };
        window(land, 14.6, 2.8, 31., 38., 0xa49883);
        window(land, 14.75, 2.2, 31.5, 37.5, GLASS);
        if i % 4 != 0 {
            window(lights, 14.9, 1.35, 33.3, 35.6, LAMP);
        }
    }
}

impl Board {
    pub(super) fn reservoirs(&self, geo: &mut Geometry) {
        let u = self.scale.recip();
        for &[a, b, c] in self.map.plant_lanes() {
            for [p, q] in [[a, b], [b, c]] {
                let d = (q - p).normalize();
                for (radius, lift, paint) in [(8., 0.17, 0xb39a78), (5.5, 0.20, 0x605756)] {
                    let side = d.perp() * radius;
                    let corners = [
                        p - side - d * 6.,
                        p + side - d * 6.,
                        q + side + d * 6.,
                        q - side + d * 6.,
                    ];
                    self.drape(&mut geo.land, corners.map(|v| v * u), lift, paint);
                }
            }
        }
        self.street_meters(&mut geo.land);
        for (r, lane) in self.map.reservoirs.iter().zip(self.map.plant_lanes()) {
            self.riparian_trees(&mut geo.land, r);
            let origin = Vec2::from(r.dam(self.scale));
            let dir = (origin.y - r.centre(self.scale)[1]).signum();
            let key = woods::pattern((origin / 25.).round().as_ivec2());
            let roof = match self.id {
                2 => [0x934d35, 0x655350, 0x897764],
                3 => [0x7b4241, 0x52697f, 0x9ba4ac],
                _ => [COPPER, 0x565664, 0x975239],
            }[key as usize % 3];
            let pos = |x: f32, z: f32| (origin + vec2(x, z * dir)) * u;
            let at = |x, z, h| point(pos(x, z), h * u);
            let land = &mut geo.land;
            let span = half_width(r);
            let first = land.points.len();
            let bays = if r.metropolitan { 7 } else { 4 };
            let width = 2. * span;
            // The stone abutments seat into the shore at either end.
            land.block(at(0., 4., 1.), vec3(width, 24., 28.) * u, 0x635f63);
            land.block(at(0., 10., 0.), vec3(width, 16., 36.) * u, STONE);
            land.block(at(0., 4., 13.5), vec3(width + 3., 1., 30.) * u, METAL);
            for side in [-1., 1.] {
                land.block(
                    at(0., 4. + side * 13., 15.),
                    vec3(width, 2., 1.8) * u,
                    STONE,
                );
                for i in 0..=bays {
                    let x = side * span * i as f32 / bays as f32;
                    if i == 0 && side < 0. {
                        continue;
                    }
                    land.block(at(x, 4., 5.), vec3(7., 23., 34.) * u, STONE);
                    geo.fire
                        .block(at(x, 18., 18.), vec3(1.8, 1.8, 1.8) * u, LAMP);
                }
                for i in 0..bays {
                    let x = side * span * (i as f32 + 0.5) / bays as f32;
                    land.block(at(x, -10., 2.), vec3(34., 16., 3.) * u, GLASS);
                    for j in -1..=1 {
                        land.block(
                            at(x + j as f32 * 10., -12., 2.),
                            vec3(1.4, 16., 2.) * u,
                            STONE,
                        );
                    }
                }
            }
            // Central control room with lifting machinery over the gates.
            // Support the landward side of the control room on the dam.
            land.block(at(0., 12., 6.), vec3(66., 18., 21.) * u, STONE);
            if self.ruined_at(pos(0., 12.)) {
                land.block(at(-15., 12., 17.), vec3(25., 4., 11.) * u, METAL);
            } else {
                land.block(at(0., 12., 21.), vec3(65., 14., 19.) * u, STONE);
                land.block(at(0., 12., 28.5), vec3(70., 3., 23.) * u, roof);
                for i in -4..=4 {
                    let x = i as f32 * 6.5;
                    for side in [-1., 1.] {
                        geo.fire
                            .block(at(x, 12. + 10. * side, 23.), vec3(2.6, 2.3, 1.2) * u, LAMP);
                    }
                }
            }
            // The metropolitan systems use twin draw-off towers. A narrow
            // service walk crosses on piers above the surface of the lake.
            let (centre, spacing) = intake_axis(r, self.scale);
            for x in [-spacing, spacing]
                .into_iter()
                .take(if r.metropolitan { 2 } else { 1 })
            {
                let base = point((centre + Vec2::X * x) * u, 0.);
                intake(land, &mut geo.fire, base, dir, u);
            }
            land.weathered(first);
            // Filtration basins and a lit pumping hall on the landward side.
            let [low, high] = [-1., 1.].map(|s| s * span * 0.76);
            let height = [low, 0., high]
                .into_iter()
                .flat_map(|x| [34., 93., 154.].map(|z| self.surface(pos(x, z)) / u))
                .fold(1., f32::max);
            let pad = |x, z, h| at(x, z, height + h);
            land.block(
                at(0., 94., height * 0.5 - 1.),
                vec3(high - low, height + 2., 120.) * u,
                0x605f61,
            );
            land.block(pad(0., 94., 1.), vec3(high - low, 2., 120.) * u, 0x787477);
            // A short ramp joins the vehicle gate to the level pump court.
            let edge = |x| pad(x, 154., 2.05);
            let low = |x| {
                let p = (lane[0] + vec2(x, 0.)) * u;
                point(p, self.surface(p) + u * 0.25)
            };
            land.quad(
                edge(-6. * dir),
                low(-6. * dir),
                low(6. * dir),
                edge(6. * dir),
                METAL,
            );
            for side in [-1., 1.] {
                let x = 10. * side;
                land.taper(pad(x, 151., 2.), 0.55 * u, 0.35 * u, 9. * u, 5, METAL);
                geo.fire
                    .block(pad(x, 151., 11.), vec3(1.8, 1.4, 1.8) * u, LAMP);
            }
            for side in [-1., 1.] {
                let count = if r.metropolitan { 3 } else { 1 };
                for i in 0..count {
                    let x = side * (96. + i as f32 * 54.);
                    let base = |h| pad(x, 94., h);
                    land.taper(base(2.), 24. * u, 24. * u, 6. * u, 16, STONE);
                    land.taper(base(8.), 21. * u, 21. * u, 0.3 * u, 16, 0x355769);
                    land.block(base(9.), vec3(46., 1.4, 2.6) * u, BRASS);
                    land.taper(base(8.), 3. * u, 3. * u, 4. * u, 8, METAL);
                }
            }
            self.discharge(land, r, height);
            if self.ruined_at(pos(0., 94.)) {
                land.block(pad(0., 94., 2.5), vec3(111., 1., 57.) * u, METAL);
                land.block(pad(-25., 91., 5.), vec3(39., 5., 23.) * u, STONE);
                land.block(pad(32., 107., 4.), vec3(28., 3., 14.) * u, STONE);
                continue;
            }
            land.block(pad(0., 94., 12.), vec3(111., 20., 57.) * u, 0x654843);
            land.block(pad(0., 94., 23.), vec3(115., 2., 61.) * u, METAL);
            for i in -3..=3 {
                let x = i as f32 * 15.;
                if key.is_multiple_of(2) {
                    let rise = if i % 2 == 0 { 3. } else { 1. };
                    land.block(
                        pad(x, 94., 24. + rise * 0.5),
                        vec3(12., rise, 52.) * u,
                        roof,
                    );
                } else {
                    // Narrow monitors and a glazed strip along each aisle.
                    land.block(pad(x, 94., 25.), vec3(14., 3., 52.) * u, roof);
                    land.block(pad(x, 94., 27.), vec3(4., 1.2, 47.) * u, GLASS);
                }
                for side in [-1., 1.] {
                    geo.fire
                        .block(pad(x, 94. + side * 29., 17.), vec3(5., 2., 1.4) * u, LAMP);
                }
            }
        }
    }
}

#[test]
fn intake_walks_have_rail_posts_on_both_sides_of_each_span() {
    let board = Board::new(0);
    let mut geo = Geometry::default();
    board.reservoirs(&mut geo);
    // Cover the twin and single intakes facing opposite dam orientations.
    for lake in board.map.reservoirs {
        let dam = Vec2::from(lake.dam(board.scale));
        let dir = (dam.y - lake.centre(board.scale)[1]).signum();
        let x = if lake.metropolitan { -138. } else { -98. };
        for side in [-1., 1.] {
            for span in [46.0..89., 89.0..132.] {
                let post = geo.land.points.iter().any(|&v| {
                    let v = Vec3::from(v) * board.scale;
                    ((v.x - dam.x - x) * side - 4.).abs() < 0.6
                        && (15.5..17.).contains(&v.y)
                        && span.contains(&((dam.y - v.z) * dir))
                });
                assert!(post, "missing rail at {}", lake.name);
            }
        }
    }
}

#[test]
fn municipal_dams_face_open_water_and_have_lit_pump_houses() {
    for index in 0..maps::COUNT {
        let board = Board::new(index);
        let mut geo = Geometry::default();
        board.reservoirs(&mut geo);
        for (r, lane) in board.map.reservoirs.iter().zip(board.map.plant_lanes()) {
            let p = Vec2::from(r.dam(board.scale));
            let forward = (p - Vec2::from(r.centre(board.scale))).normalize();
            for side in [-6., 6.] {
                let foot = lane[0] + vec2(side, 0.);
                assert!(
                    geo.land
                        .points
                        .iter()
                        .any(|v| (Vec3::from(*v).xz() * board.scale).distance(foot) < 0.02),
                    "ramp at {} misses its service lane",
                    r.name
                );
            }
            assert!(
                board.map.ground((p + 90. * forward).into()),
                "dry side of {}",
                r.name
            );
            assert!(
                r.contains((p - 90. * forward).into(), board.scale),
                "wet side of {}",
                r.name
            );
            assert!(
                geo.fire
                    .points
                    .iter()
                    .any(|v| Vec3::from(*v).xz().distance(p / board.scale) * board.scale < 300.),
                "missing pump lights at {}",
                r.name
            );
            assert!(
                geo.land
                    .points
                    .iter()
                    .any(
                        |v| Vec3::from(*v).xz().distance(p / board.scale) * board.scale < 300.
                            && v[1] * board.scale > 30.
                    ),
                "missing tower at {}",
                r.name
            );
        }
    }
}

#[test]
fn municipal_dams_blend_the_shore_into_the_surrounding_terrain() {
    use bevy::mesh::VertexAttributeValues;

    let board = Board::new(0);
    let lake = &board.map.reservoirs[0];
    let p = Vec2::from(lake.dam(board.scale)) / board.scale;
    let mut geo = Geometry::default();
    let triangle = [p + vec2(0., 0.05), p + vec2(0., 0.55), p + vec2(0.5, 0.55)]
        .map(|q| (board.landform(q), board.shore(q)));
    board.coast(&mut geo, triangle, board.paint.water);
    let mesh = geo.land.mesh();
    let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("no terrain colours")
    };
    assert_ne!(
        colours[0], colours[1],
        "flat shading exposes grid cells at the shoreline"
    );
}

impl Board {
    // Small stands on the dry bank, leaving the dam face and intake clear.
    fn riparian_trees(&self, land: &mut Batch, lake: &maps::Reservoir) {
        let u = self.scale.recip();
        self.map.visit_bank_trees(lake, |p, height, variant| {
            let q = p * u;
            let h = height * u;
            let species = if variant == 0 {
                Species::Poplar
            } else {
                Species::Birch
            };
            let key = woods::pattern(p.round().as_ivec2());
            let spread = 0.31 + woods::byte(key, 1) * 0.16;
            let shade = mix(
                self.paint.pine[variant],
                self.paint.floor[2],
                0.32 * woods::byte(key, 3),
            );
            self.brush(land, q, key, (h * 0.24).min(3.8 * u));
            self.plant_tree(land, q, h, h * spread, shade, species);
        });
    }

    #[cfg(test)]
    pub(super) fn water_lane_intersects(&self, area: Rect) -> bool {
        self.map
            .water_lane_intersects(area.center(), area.half_size())
    }
}

#[test]
fn municipal_dams_have_a_dry_service_link_to_a_road() {
    for i in 0..maps::COUNT {
        let board = Board::new(i);
        let lanes = board.map.plant_lanes();
        assert_eq!(lanes.len(), board.map.reservoirs.len());
        let km = lanes
            .iter()
            .map(|[a, b, c]| (a.distance(*b) + b.distance(*c)) / 1000.)
            .sum::<f32>();
        println!(
            "{} | {} waterworks links | {km:.1} km of service lanes",
            board.map.name,
            lanes.len()
        );
        for (lake, lane) in board.map.reservoirs.iter().zip(lanes) {
            let dam = Vec2::from(lake.dam(board.scale));
            let forward = (dam - Vec2::from(lake.centre(board.scale))).normalize();
            let ramp = dam + forward * 154.;
            assert_eq!(lane[0].x, ramp.x);
            assert!(board.map.segment_open(ramp.into(), lane[0].into()));
            assert!(
                near_lane(board.map, lane[2], false, 1.) || near_lane(board.map, lane[2], true, 1.),
                "{} road",
                lake.name
            );
            for &[a, b] in lane.array_windows::<2>() {
                let steps = (a.distance(b) / 10.).ceil() as usize;
                for j in 0..=steps {
                    let p = a.lerp(b, j as f32 / steps as f32);
                    let area = Rect::from_center_size(p, Vec2::splat(4.));
                    assert!(board.water_lane_intersects(area));
                    assert!(
                        !board.rail_intersects(area, 0.),
                        "{} rail at {p}",
                        lake.name
                    );
                    assert!(
                        board.map.park_at(p.into()).is_none() && board.map.shore(p.into()) > 8.,
                        "{} water or park at {p}",
                        lake.name
                    );
                    assert!(
                        !board.map.buildings.iter().any(|v| Rect::from_center_size(
                            v.pos.into(),
                            v.size.into()
                        )
                        .contains(p))
                    );
                }
            }
        }
    }
}

#[test]
fn municipal_dams_keep_shoreline_vegetation_on_land_and_off_paths() {
    for i in 0..maps::COUNT {
        let board = Board::new(i);
        for lake in board.map.reservoirs {
            let mut trees = Batch::default();
            board.riparian_trees(&mut trees, lake);
            assert!(
                !trees.points.is_empty(),
                "no vegetation around {}",
                lake.name
            );
            for v in trees.points {
                let p = Vec3::from(v).xz() * board.scale;
                assert!((0.0..55.).contains(&board.map.shore(p.into())));
                assert!(!board.water_lane_intersects(Rect::from_center_size(p, Vec2::ZERO)));
            }
        }
    }
}

#[test]
fn treated_water_leaves_the_pump_hall_through_a_pipe() {
    for index in 0..maps::COUNT {
        let b = Board::new(index);
        let mut geo = Geometry::default();
        b.reservoirs(&mut geo);
        let has_fitting = |p: Vec2, radius: f32| {
            geo.land
                .points
                .iter()
                .any(|&v| (Vec3::from(v).xz() * b.scale).distance(p) < radius)
        };
        for lake in b.map.reservoirs {
            let p = Vec2::from(lake.dam(b.scale));
            let dir = (p.y - lake.centre(b.scale)[1]).signum();
            for offset in [28., 39.] {
                assert!(
                    has_fitting(p + vec2(offset, 126. * dir), 4.),
                    "no outlet at {}",
                    lake.name
                );
            }
            assert!(
                has_fitting(p + vec2(28., 206. * dir), 0.1),
                "missing distribution box at {}",
                lake.name
            );
        }
        for town in &b.map.buildings {
            assert!(
                town.portals()
                    .into_iter()
                    .any(|p| has_fitting(p.into(), 0.1)),
                "missing meter at {}",
                town.name
            );
        }
    }
}

#[test]
fn filtration_pads_span_the_outermost_tanks() {
    let board = Board::new(0);
    let mut geo = Geometry::default();
    board.reservoirs(&mut geo);
    for lake in board.map.reservoirs {
        let dam = Vec2::from(lake.dam(board.scale));
        let dir = (dam.y - lake.centre(board.scale)[1]).signum();
        let outer = if lake.metropolitan { 228. } else { 120. };
        for side in [-1., 1.] {
            assert!(
                geo.land.points.iter().any(|&[x, _, z]| {
                    let offset = vec2(x, z) * board.scale - dam;
                    (offset.y * dir - 154.).abs() < 0.01
                        && offset.x * side > outer
                        && offset.x.abs() < 250.
                }),
                "missing apron at {}",
                lake.name
            );
        }
    }
}
