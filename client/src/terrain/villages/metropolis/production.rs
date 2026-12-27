//! Secondary works that share a district and its freight lines with the main
//! furnace, turbine or gantry. The silhouette stays loaded at sector scale.
use super::*;

const ENAMEL: u32 = 0x97aba7;
const OXIDE: u32 = 0x8e4731;
const PIPE: u32 = 0xc28c4a;
const SLATE: u32 = 0x42525c;

impl Parcel {
    // Above the setback, access to the steam main runs along the ledge.
    // Below it, spread the load with short battered concrete counterforts.
    fn service_gallery(&self, board: &Board, land: &mut Batch, deck: f32) {
        let Some((level, cut)) = self.terrace(deck) else {
            return;
        };
        let u = self.metre;
        for side in [Vec3::X, Vec3::NEG_X, Vec3::NEG_Z] {
            let across = Vec3::Y.cross(side);
            let extent = self.half.dot(side.xz().abs());
            let inset = cut.dot(side.xz().abs());
            let length = self.half.dot(across.xz().abs());
            let at = |x: f32, y: f32, z: f32| {
                self.origin + (side * (extent + z) + across * x + Vec3::Y * y) * u
            };
            let grade = |x| (board.surface(at(x, 0., 0.).xz()) - self.origin.y) / u;
            let step = length * 0.3;
            let low = [-3., 0., 3.].map(|i| grade(step * i));
            if low.into_iter().all(|g| g > level - 2.) {
                continue;
            }
            let pipe = |x| at(x, level + 1.45, -0.42);
            self.girder(land, pipe(-3. * step), pipe(3. * step), 0.81, PIPE);
            for i in -3..=3 {
                let x = step * i as f32;
                let ground = grade(x);
                if ground >= level + 2. {
                    continue;
                }
                land.block(at(x, level + 0.84, -0.42), vec3(0.67, 1.85, 0.67) * u, IRON);
                if ground < level - 2. {
                    let shoulder = at(x, level - 0.20, 0.32);
                    let foot = at(x, ground - 1.4, 2.);
                    let inner = |p: Vec3| p - side * (2.2 * u);
                    let half = across * (1.1 * u);
                    land.quad(
                        foot - half,
                        foot + half,
                        shoulder + half,
                        shoulder - half,
                        0x82776b,
                    );
                    land.quad(
                        shoulder - half,
                        shoulder + half,
                        inner(shoulder) + half,
                        inner(shoulder) - half,
                        STONE,
                    );
                    for (offset, a, b) in [(half, foot, shoulder), (-half, shoulder, foot)] {
                        land.quad(
                            a + offset,
                            inner(a) + offset,
                            inner(b) + offset,
                            b + offset,
                            0x665c56,
                        );
                    }
                }
                if i == 3 {
                    continue;
                }
                let centre = at(x + 0.5 * step, deck - 3.25, 0.14 - inset);
                let width = across * (0.36 * step * u);
                let height = Vec3::Y * (1.5 * u);
                land.quad(
                    centre - width - height,
                    centre + width - height,
                    centre + width + height,
                    centre - width + height,
                    GLASS,
                );
                let lip = side * (0.22 * u);
                self.girder(
                    land,
                    centre - width + lip,
                    centre + width + lip,
                    0.55,
                    0x908478,
                );
            }
        }
    }

    // Only split foundations with room for a service floor. The upper
    // retaining wall steps in behind the lower one on three sides, leaving
    // the street face flush for the access ramp.
    fn terrace(&self, deck: f32) -> Option<(f32, Vec2)> {
        (self.base < -12.).then(|| {
            (
                deck + (self.base - deck) * 0.42,
                self.half * vec2(0.045, 0.075),
            )
        })
    }

    pub(super) fn plinth(&self, plant: &mut Batch, deck: f32, paint: u32) {
        let [w, d] = self.half.to_array();
        let ring = |y, cut: Vec2| {
            let x = w - cut.x;
            let z = cut.y - d;
            [(x, d), (x, z), (-x, z), (-x, d)].map(|(x, z)| self.at(x, y, z))
        };
        let walls = |mesh: &mut Batch, a: [Vec3; 4], b: [Vec3; 4], colour| {
            for i in 0..4 {
                let j = (i + 1) % 4;
                mesh.quad(a[i], a[j], b[j], b[i], colour);
            }
        };
        let foot = ring(self.base, Vec2::ZERO);
        let [a, b, c, d] = if let Some((y, cut)) = self.terrace(deck) {
            let bench = ring(y, Vec2::ZERO);
            let inset = ring(y, cut);
            let top = ring(deck, cut);
            walls(plant, foot, bench, 0x635d5a);
            walls(plant, bench, inset, 0x93897a);
            walls(plant, inset, top, paint);
            top
        } else {
            let top = ring(deck, Vec2::ZERO);
            walls(plant, foot, top, paint);
            top
        };
        plant.quad(a, b, c, d, paint);
    }

    // The receiving shed sits parallel to the street, leaving a truck lane
    // at one end. The canopy is cantilevered over the loading doors.
    fn intake(&self, geo: &mut Geometry, detail: bool, direction: f32) {
        let [w, d] = self.half.to_array();
        let x = direction * w * 0.21;
        let plant = &mut geo.land;
        if !detail {
            self.plinth(plant, 2., 0x514d51);
            self.solid(
                plant,
                [x, 11., d * 0.53],
                [1.31 * w, 18., d * 0.60],
                0x73544c,
            );
            self.solid(plant, [x, 20.5, d * 0.53], [1.35 * w, 1.5, d * 0.64], SLATE);
            self.solid(
                plant,
                [x, 22.8, d * 0.53],
                [1.13 * w, 3.3, d * 0.24],
                0x798084,
            );
            geo.fire.block(
                self.at(x, 15., d * 0.835),
                vec3(3., 1.4, 1.) * self.metre,
                LIGHT,
            );
            return;
        }
        let canopy = d * 0.895;
        self.solid(plant, [x, 12.8, canopy], [1.32 * w, 1., 0.15 * d], IRON);
        self.panel(
            plant,
            self.at(x, 22.7, 0.65 * d + 0.14),
            1.04 * w,
            2.,
            GLASS,
        );
        for i in -2..=2 {
            let col = x + i as f32 * w * 0.25;
            self.panel(plant, self.at(col, 7., d * 0.83 + 0.1), 0.18 * w, 9.8, IRON);
            for side in [-1., 1.] {
                self.solid(
                    plant,
                    [col + side * 0.1 * w, 4.1, 0.87 * d],
                    [0.83, 4.2, 0.83],
                    PIPE,
                );
            }
            if i == -1 || i == 2 {
                self.panel(
                    &mut geo.fire,
                    self.at(col, 16.5, d * 0.83 + 0.21),
                    w * 0.12,
                    2.2,
                    LIGHT,
                );
            }
            if i != 0 {
                self.panel(
                    plant,
                    self.at(col, 16.5, d * 0.83 + 0.12),
                    w * 0.21,
                    3.6,
                    GLASS,
                );
            }
        }
        // Contrasting stripes on the loading apron, away from the shadowed doors.
        for i in -2..=2 {
            let z = d * (0.5 + 0.17 * i as f32);
            self.solid(
                plant,
                [-0.68 * w * direction, 2.11, z],
                [0.33 * w, 0.16, 0.65],
                0xcba870,
            );
        }
    }

    pub(super) fn bulk_handling(&self, geo: &mut Geometry, kind: Settlement, detail: bool) {
        let [w, d] = self.half.to_array();
        let u = self.metre;
        let r = w.min(d) * 0.216;
        let direction = if self.variant.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let x = 0.71 * w * direction;
        let z = -0.39 * d;
        let port = kind == Settlement::Port;
        let h = if port { 42. } else { 54. } + (self.variant % 4) as f32 * 3.;
        self.intake(geo, detail, direction);
        let plant = &mut geo.land;
        // Cylindrical hot-blast stoves have rounded caps. Silo roofs have a
        // steeper pitch and rise to the intake spouts beneath the gallery.
        for i in 0..3 {
            let col = direction * w * (0.19 - 0.46 * i as f32);
            let pos = |y| self.at(col, y, z);
            let paint = if port {
                0xaaa596
            } else {
                [0x82513d, 0x865a49, 0x6a4641][i]
            };
            if !detail {
                plant.taper(pos(2.), r * u, r * u, (h - 2.) * u, 8, paint);
                plant.taper(
                    pos(h),
                    r * u,
                    if port { r * 0.22 * u } else { r * 0.6 * u },
                    7. * u,
                    8,
                    if port { SLATE } else { IRON },
                );
            } else {
                for y in [h * 0.36, h - 3.] {
                    plant.taper(
                        pos(y),
                        r * 1.025 * u,
                        r * 1.025 * u,
                        1.35 * u,
                        8,
                        if port { 0x695d51 } else { PIPE },
                    );
                }
                self.solid(plant, [col, h + 8., z], [3.3, 3., 3.3], IRON);
            }
        }
        if !detail {
            if port {
                self.solid(
                    plant,
                    [x, h * 0.5 + 8., z],
                    [0.32 * w, h + 14., d * 0.52],
                    SLATE,
                );
                self.solid(plant, [x, h + 16., z], [0.39 * w, 6., d * 0.57], ENAMEL);
            } else {
                plant.taper(
                    self.at(x, 2., z),
                    0.74 * r * u,
                    0.46 * r * u,
                    (h + 30.) * u,
                    10,
                    IRON,
                );
                plant.taper(
                    self.at(x, h + 21., z),
                    0.58 * r * u,
                    0.55 * r * u,
                    6. * u,
                    10,
                    OXIDE,
                );
            }
            self.solid(
                plant,
                [0., h + 11., z],
                [1.57 * w, 5., 5.5],
                if port { 0x9a653e } else { 0x4d5856 },
            );
            self.girder(
                plant,
                self.at(x, 19., 0.48 * d),
                self.at(x, h + 9., z),
                4.8,
                BRONZE,
            );
            let beacon = if port { h + 19.4 } else { h + 32.4 };
            geo.fire
                .block(self.at(x, beacon, z), Vec3::splat(1.45 * u), 0xff6034);
            return;
        }
        let top = h + 14.1;
        for side in [-1., 1.] {
            self.solid(
                plant,
                [0., top, z + side * 2.5],
                [1.54 * w, 1.45, 0.9],
                PIPE,
            );
        }
        for i in -4..=4 {
            self.solid(
                plant,
                [w * 0.15 * i as f32, top - 1., z],
                [1., 1., 7.],
                IRON,
            );
        }
        if port {
            self.panel(
                plant,
                self.at(x, h + 16., z + d * 0.285 + 0.13),
                w * 0.3,
                3.,
                GLASS,
            );
        } else {
            plant.taper(
                self.at(x, h + 32., z),
                0.38 * r * u,
                0.38 * r * u,
                0.1 * u,
                10,
                0x191920,
            );
        }
    }

    pub(super) fn tank_farm(&self, geo: &mut Geometry, detail: bool) {
        let [w, d] = self.half.to_array();
        let u = self.metre;
        let direction = if self.variant.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let r = w.min(d);
        let plant = &mut geo.land;
        let tower = direction * w * 0.73;
        if !detail {
            self.plinth(plant, 2., 0x514d51);
            // A narrow recovery stack with a wider condenser head.
            self.solid(
                plant,
                [tower, 25., 0.6 * d],
                [w * 0.27, 46., d * 0.32],
                SLATE,
            );
            self.solid(
                plant,
                [tower, 48.5, 0.6 * d],
                [w * 0.32, 2., d * 0.37],
                OXIDE,
            );
            self.solid(
                plant,
                [-0.23 * direction * w, 9., 0.69 * d],
                [1.29 * w, 14., 0.37 * d],
                0x795b44,
            );
            self.solid(
                plant,
                [-0.23 * direction * w, 16.7, 0.69 * d],
                [1.34 * w, 1.65, 0.41 * d],
                0x677b7e,
            );
            geo.fire
                .block(self.at(tower, 50., 0.6 * d), Vec3::splat(u * 1.5), LIGHT);
        }
        for (col, radius, h, paint) in [(-0.46, 0.449, 29., 0x928783), (0.48, 0.372, 24., 0x678383)]
        {
            let x = col * w * direction;
            let z = -0.37 * d;
            let tank = |y| self.at(x, y, z);
            let radius = radius * r;
            if !detail {
                plant.taper(tank(2.), radius * u, radius * u, (h - 2.) * u, 12, paint);
                plant.taper(tank(h), radius * u, radius * 0.16 * u, 2.8 * u, 12, ENAMEL);
            } else {
                plant.taper(
                    tank(h - 5.),
                    radius * 1.012 * u,
                    radius * 1.012 * u,
                    2.3 * u,
                    12,
                    OXIDE,
                );
                plant.taper(
                    tank(h + 2.8),
                    radius * 0.17 * u,
                    radius * 0.17 * u,
                    1.2 * u,
                    8,
                    IRON,
                );
                self.girder(
                    plant,
                    tank(h + 3.35),
                    self.at(x, h + 1., z + radius),
                    1.85,
                    SLATE,
                );
                for offset in [0., 2.65] {
                    self.solid(plant, [x + offset, 9., d * 0.09], [1.45, 14., 1.45], PIPE);
                    self.solid(
                        plant,
                        [x + offset, 15., z * 0.5],
                        [1.65, 1.72, 0.58 * d],
                        PIPE,
                    );
                }
            }
        }
        if !detail {
            return;
        }
        for i in -2..=2 {
            let x = w * (i as f32 * 0.22 - 0.23) * direction;
            self.panel(
                plant,
                self.at(x, 10., 0.875 * d + 0.14),
                w * 0.16,
                7.,
                GLASS,
            );
            self.solid(plant, [x, 19., d * 0.69], [0.13 * w, 3.4, d * 0.27], IRON);
        }
        for y in [12., 24., 36., 45.] {
            self.solid(
                plant,
                [tower, y, d * 0.60],
                [0.32 * w, 1.5, 0.39 * d],
                BRONZE,
            );
        }
        for offset in [0., 2.65] {
            self.solid(
                plant,
                [0., 4. + offset, 0.09 * d],
                [w * 1.6, 1.56, 1.75],
                PIPE,
            );
            self.solid(
                plant,
                [tower, 4. + offset, 0.3 * d],
                [1.72, 1.74, 0.45 * d],
                PIPE,
            );
        }
        geo.fire.block(
            self.at(tower, 40., 0.76 * d + 0.18),
            vec3(w * 0.17, 2., 0.4) * u,
            LIGHT,
        );
    }
}

impl Parcel {
    // Landings are level with the receiving hall. Follow the retaining
    // wall to a point just above the sloping pavement on the uphill side.
    pub(super) fn access(&self, board: &Board, land: &mut Batch, high: f32, width: f32) {
        let [w, d] = self.half.to_array();
        let u = self.metre;
        self.service_gallery(board, land, high);
        let centre = d + width * 0.5;
        let curb = |x| (board.surface(self.at(x, 0., centre).xz()) - self.origin.y) / u + 0.82;
        let sign = if curb(w * 0.9) > curb(-w * 0.9) {
            1.
        } else {
            -1.
        };
        let x = w * 0.91 * sign;
        let landing = curb(x);
        let span = ((high - landing) * 6.).clamp(w * 0.38, w * 1.46);
        let top = x - span * sign;
        let wall = |t: f32| self.at(top + (x - top) * t, high + (landing - high) * t, centre);
        // Fill the side down to terrain, without a horizontal ledge
        // protruding through the road at the bottom.
        let dz = Vec3::Z * (width * 0.5 * u);
        let outer = |p: Vec3| p + dz;
        let upper = wall(0.);
        let lower = wall(1.);
        let (a, b) = if sign > 0. {
            (upper, lower)
        } else {
            (lower, upper)
        };
        let foot = |p: Vec3| p.with_y(board.surface(p.xz()) - u);
        land.quad(a - dz, a + dz, b + dz, b - dz, 0x837a70);
        land.quad(foot(a + dz), foot(b + dz), b + dz, a + dz, 0x5d5754);
        let pad = (top - sign * w * 0.13 + top) * 0.5;
        self.solid(
            land,
            [pad, (high + self.base) * 0.5, centre],
            [0.13 * w, high - self.base, width],
            0x766d65,
        );
        // Painted wheel guards and tall pilasters break up exposed concrete.
        self.girder(
            land,
            outer(upper) + Vec3::Y * 0.34 * u,
            outer(lower) + Vec3::Y * 0.34 * u,
            0.82,
            PIPE,
        );
        // Leave the ramp throat clear. Guard the exposed edge along the
        // receiving hall with a painted top rail on cast-iron stanchions.
        if self.base < -8. {
            let start = -0.94 * w * sign;
            let end = top - 0.13 * w * sign;
            let length = (end - start).abs();
            let runs = (length / 7.).ceil().max(1.) as usize;
            let z = d - 0.34;
            self.solid(
                land,
                [(start + end) * 0.5, high + 1.38, z],
                [length + 0.52, 0.38, 0.46],
                PIPE,
            );
            for j in 0..=runs {
                let x = start + (end - start) * j as f32 / runs as f32;
                self.solid(land, [x, high + 0.63, z], [0.44, 1.32, 0.44], IRON);
            }
        }
        for i in -3..=3 {
            let x = i as f32 * 0.30 * w;
            if sign * (x - top) > -0.13 * w {
                continue;
            }
            let h = high - curb(x);
            if h > 6. {
                self.solid(
                    land,
                    [x, high - h * 0.5 - 1., d],
                    [1.6, h + 1., 1.7],
                    0x76706a,
                );
            }
            // Utility bays open onto the pavement beneath the receiving
            // hall. Stagger their canopies with the uphill pavement.
            let bay = x + 0.15 * w * sign;
            if sign * (bay - top) > -0.28 * w || bay.abs() > 0.8 * w {
                continue;
            }
            let width = (w * 0.195).min(10.);
            let half = 0.5 * width + 0.54;
            let apron = [(-half, 0.), (-half, 2.3), (half, 2.3), (half, 0.)].map(|(dx, dz)| {
                let p = self.at(bay + dx, 0., d + dz).xz();
                point(p, board.surface(p) + 0.70 * u)
            });
            let ceiling = self.origin.y + (high - 7.) * u;
            if apron.iter().any(|p| p.y > ceiling) {
                continue;
            }
            let [a, b, c, e] = architecture::landing(land, apron, u, 0.42);
            land.quad(a, b, c, e, 0x948479);
            let threshold = (a.y - self.origin.y) / u;
            self.panel(
                land,
                self.at(bay, threshold + 2.2, d + 0.2),
                width,
                4.4,
                IRON,
            );
            let paint = [0x6f6861, 0x4e6668, 0x8a5946][(self.variant + (i + 3) as usize) % 3];
            self.solid(
                land,
                [bay, threshold + 5., d + 1.2],
                [width + 1.4, 0.8, 2.8],
                paint,
            );
            if high - threshold > 11. {
                self.panel(land, self.at(bay, high - 3.4, d + 0.15), width, 2.75, GLASS);
                self.panel(land, self.at(bay, high - 3.4, d + 0.3), 0.54, 2.8, STONE);
            }
        }
    }

    // A low rolling line with a roof monitor on one side, a dust collector
    // and a single banded exhaust stack at the opposite end.
    pub(super) fn rolling_mill(&self, geo: &mut Geometry, detail: bool) {
        let [w, d] = self.half.to_array();
        let u = self.metre;
        let r = w.min(d);
        let side = if self.variant.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let x = 0.64 * w * side;
        let z = -0.44 * d;
        let batch = self.variant % 3;
        let h = 67. + batch as f32 * 6.;
        let flue = |y| self.at(x, y, z);
        let plant = &mut geo.land;
        if !detail {
            self.plinth(plant, 2., 0x514d51);
            self.solid(
                plant,
                [-0.31 * w * side, 18., -0.31 * d],
                [1.17 * w, 32., 1.12 * d],
                [0x75574c, 0x6e7471, 0x825a47][batch],
            );
            self.solid(
                plant,
                [-0.31 * w * side, 35., -0.31 * d],
                [1.22 * w, 2., 1.17 * d],
                SLATE,
            );
            self.solid(
                plant,
                [-0.31 * w * side, 39., -0.31 * d],
                [1.05 * w, 6., 0.51 * d],
                GLASS,
            );
            self.solid(
                plant,
                [-0.31 * w * side, 43., -0.31 * d],
                [1.13 * w, 2., 0.56 * d],
                0x7c8682,
            );
            self.solid(
                plant,
                [0., 11., d * 0.6],
                [1.77 * w, 18., 0.58 * d],
                0x5b5f67,
            );
            self.solid(
                plant,
                [0., 21., d * 0.6],
                [1.84 * w, 2., 0.64 * d],
                [0x804e42, 0x74594d, 0x526e73][batch],
            );
            plant.taper(
                flue(2.),
                r * 0.21 * u,
                r * 0.104 * u,
                (h - 2.) * u,
                10,
                0x9b8f7c,
            );
            self.girder(plant, self.at(0., 27., z), flue(35.), 7., 0x69473a);
            for i in [0., 1., 2.] {
                let y = h - 6. - i * 8.;
                let rad = r * (0.108 + 0.112 * (h - y) / h) * u;
                plant.taper(flue(y), rad, rad, 3.6 * u, 10, OXIDE);
            }
            geo.fire
                .block(flue(h + 0.55), Vec3::splat(1.65 * u), 0xf86b40);
            return;
        }
        plant.taper(
            flue(h),
            r * 0.086 * u,
            r * 0.086 * u,
            0.13 * u,
            10,
            0x29202a,
        );
        for i in -3..=3 {
            let col = i as f32 * 0.239 * w;
            self.panel(
                plant,
                self.at(col, 7.5, 0.89 * d + 0.14),
                w * 0.17,
                10.,
                IRON,
            );
            let lintel = |offset| self.at(col, 16., 0.89 * d + offset);
            self.panel(plant, lintel(0.12), w * 0.173, 2.6, GLASS);
            if (i + 3 + batch as i32).rem_euclid(3) == 1 || i == -2 {
                self.panel(&mut geo.fire, lintel(0.2), w * 0.07, 1.65, LIGHT);
            }
            self.solid(
                plant,
                [col, 22.25, 0.60 * d],
                [w * 0.076, 0.76, d * 0.53],
                0x65808c,
            );
            self.solid(
                plant,
                [(i as f32 * 0.159 - 0.31) * w * side, 39., -0.31 * d],
                [1.1, 6., 0.54 * d],
                0xaca08c,
            );
        }
        for i in [-1., 1.] {
            let p = self.at(x + i * 0.13 * w, 2., 0.055 * d);
            plant.taper(p, r * 0.105 * u, r * 0.105 * u, 22. * u, 8, 0x736f69);
            plant.taper(p + Vec3::Y * 22. * u, r * 0.105 * u, 0., 4. * u, 8, BRONZE);
            self.girder(plant, p + Vec3::Y * 23. * u, flue(35.), 2., PIPE);
        }
    }
}
