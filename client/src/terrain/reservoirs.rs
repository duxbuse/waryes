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
            let pos = |x: f32, z: f32| (origin + vec2(x, z * dir)) * u;
            let at = |x, z, h| point(pos(x, z), h * u);
            let land = &mut geo.land;
            let span = if r.metropolitan { 320. } else { 205. };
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
                land.block(at(0., 12., 28.5), vec3(70., 3., 23.) * u, COPPER);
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
            let towers: &[f32] = if r.metropolitan {
                &[-138., 138.]
            } else {
                &[-98.]
            };
            for &x in towers {
                land.block(at(x, -87., 12.5), vec3(9., 3., 170.) * u, STONE);
                for side in [-1., 1.] {
                    land.block(at(x + side * 4., -87., 15.), vec3(0.9, 2., 165.) * u, BRASS);
                }
                for z in [-46., -89., -132.] {
                    land.taper(at(x, z, -11.), 3.8 * u, 2.8 * u, 24. * u, 8, STONE);
                }
                let tower = |h| at(x, -172., h);
                land.taper(tower(-12.), 14. * u, 10. * u, 40. * u, 12, STONE);
                land.taper(tower(25.), 12. * u, 17. * u, 4. * u, 12, METAL);
                land.taper(tower(29.), 15. * u, 15. * u, 10. * u, 12, 0x705b52);
                land.taper(tower(39.), 18. * u, 2. * u, 9. * u, 12, COPPER);
                land.taper(tower(48.), 1.6 * u, 0.9 * u, 5. * u, 5, BRASS);
                geo.fire.block(tower(54.), Vec3::splat(2. * u), LAMP);
                for i in 0..12 {
                    let offset = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.) * 15.;
                    geo.fire.block(
                        at(x + offset.x, -172. + offset.y, 34.),
                        vec3(1.5, 3., 1.5) * u,
                        LAMP,
                    );
                }
            }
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
                land.block(pad(x, 94., 25.), vec3(10., 3., 52.) * u, COPPER);
                for side in [-1., 1.] {
                    geo.fire
                        .block(pad(x, 94. + side * 29., 17.), vec3(5., 2., 1.4) * u, LAMP);
                }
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
    board.coast(&mut geo, triangle, 0x454545, board.paint.water);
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
            let base = point(q, self.surface(q));
            let color = self.paint.pine[variant];
            land.taper(base, 0.72 * u, 0.38 * u, h * 0.48, 4, 0x463c39);
            land.taper(
                base + Vec3::Y * h * 0.30,
                h * 0.33,
                h * 0.16,
                h * 0.72,
                5,
                color,
            );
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
