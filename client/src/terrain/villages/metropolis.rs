//! Dense office blocks and industrial plants. Each building has a level
//! podium set into its own sloping parcel and independent health.
mod production;
use super::*;

const BRONZE: u32 = 0xa47d52;
const RUST: u32 = 0xa45238;
const GLASS: u32 = 0x283342;

struct Parcel {
    origin: Vec3,
    metre: f32,
    base: f32,
    half: Vec2,
    variant: usize,
}

impl Board {
    pub(super) fn metropolis(
        &self,
        geo: &mut Geometry,
        block: &Block,
        city: City,
        seed: usize,
        ruined: bool,
        detail: Option<IVec2>,
    ) {
        let kind = city.kind;
        if ruined && detail.is_some() {
            return;
        }
        for lot in block.metropolitan_lots(self.scale, seed, kind) {
            let maps::districts::MetropolitanLot {
                centre,
                half,
                variant,
                height,
                annex,
            } = lot;
            if detail.is_some_and(|tile| (centre * 0.5).floor().as_ivec2() != tile) {
                continue;
            }
            if ruined || self.ruined_at(centre) {
                if detail.is_some() {
                    continue;
                }
                self.rubble(&mut geo.land, centre, half, variant);
                continue;
            }
            let mut low = self.surface(centre);
            let mut high = low;
            for dx in [-1., 0., 1.] {
                for dz in [-1., 0., 1.] {
                    let y = self.surface(centre + vec2(dx, dz) * half / self.scale);
                    low = low.min(y);
                    high = high.max(y);
                }
            }
            let site = Parcel {
                origin: point(centre, high + 1. / self.scale),
                metre: self.scale.recip(),
                base: (low - high) * self.scale - 3.,
                half,
                variant,
            };
            let start = geo.land.points.len();
            if block.kind == b'x' {
                site.tower(geo, city, height, detail.is_some());
            } else {
                // Neighbouring lots have a fixed stride of 17, rows 34, and
                // blocks 11. Seven keeps all three from repeating in lockstep.
                match variant % 7 {
                    _ if annex => site.annex(geo, detail.is_some()),
                    0 | 1 => site.bulk_handling(geo, kind, detail.is_some()),
                    3 | 5 => site.tank_farm(geo, detail.is_some()),
                    6 if kind == Settlement::Steelworks => site.rolling_mill(geo, detail.is_some()),
                    _ => site.industry(geo, kind, detail.is_some()),
                }
                if detail.is_some() {
                    // Across a narrow alley, reserve two metres for the
                    // opposite counterforts and 60 cm for the wheel guard.
                    let width = block
                        .metropolitan_lots(self.scale, seed, kind)
                        .filter_map(|next| {
                            let delta = (next.centre - centre) * self.scale;
                            let span = next.half + half;
                            (delta.y > 0. && delta.x.abs() < span.x)
                                .then_some(delta.y - span.y - 2.6)
                        })
                        .fold(6., f32::min);
                    site.access(self, &mut geo.land, if annex { 1. } else { 2. }, width);
                }
            }
            if block.kind == b'i' {
                // Weather the service buildings beside the furnaces with
                // oxide or zinc. Do not recolour lamps or cargo on the cranes.
                let filter = match city.finish {
                    Finish::Oxide => [1.24, 0.84, 0.71],
                    Finish::Zinc => [0.94, 1.22, 1.38],
                    Finish::Harbour => [0.63, 0.86, 0.93],
                    _ => [1.; 3],
                };
                for colour in &mut geo.land.colors[start..] {
                    for i in 0..3 {
                        colour[i] *= filter[i];
                    }
                }
            }
            geo.land.architecture(start, self.id);
        }
    }
    // A collapsed lot loses the level podium. Keep both the ash and the
    // three broken walls on the slope, including the downhill side.
    pub(in crate::terrain) fn rubble(
        &self,
        land: &mut Batch,
        centre: Vec2,
        half: Vec2,
        variant: usize,
    ) {
        let extent = half / self.scale;
        self.slab(land, centre, 2. * extent, 0x53484c);
        let at = |x, z, h| {
            let p = centre + vec2(x, z) * extent;
            point(p, self.surface(p) + h / self.scale)
        };
        for (i, x) in [-0.57, 0., 0.57].into_iter().enumerate() {
            let h = 4. + ((variant + i * 3) % 7) as f32;
            let z = if i == 1 { -0.38 } else { 0.35 };
            let peak = at(x, z, h);
            let rim = [(-0.28, -0.35), (-0.28, 0.35), (0.28, 0.35), (0.28, -0.35)]
                .map(|(dx, dz)| at(x + dx, z + dz, 0.8));
            let base = [(-0.21, -0.14), (-0.21, 0.14), (0.21, 0.14), (0.21, -0.14)]
                .map(|(dx, dz)| at(x + dx, -z + dz, 0.));
            let top: [Vec3; 4] = std::array::from_fn(|j| {
                base[j] + Vec3::Y * h * [1., 0.9, 0.55, 0.65][j] / self.scale
            });
            for j in 0..4 {
                let k = (j + 1) % 4;
                land.tri(rim[j], rim[k], peak, IRON);
                land.quad(base[j], base[k], top[k], top[j], 0x493d40);
            }
            land.quad(top[0], top[1], top[2], top[3], 0x69585a);
        }
    }
}

impl Parcel {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + vec3(x, y, z) * self.metre
    }

    fn solid(&self, batch: &mut Batch, [x, y, z]: [f32; 3], size: [f32; 3], colour: u32) {
        batch.block(self.at(x, y, z), Vec3::from(size) * self.metre, colour);
    }

    fn panel(&self, batch: &mut Batch, p: Vec3, width: f32, height: f32, colour: u32) {
        let x = Vec3::X * width * 0.5 * self.metre;
        let y = Vec3::Y * height * 0.5 * self.metre;
        batch.quad(p - x - y, p + x - y, p + x + y, p - x + y, colour);
    }

    // The exchange hall addresses the street under an open colonnade.
    // A clock drum keeps the surveyed height above the lower copper roof.
    fn exchange_hall(&self, geo: &mut Geometry, height: f32, detail: bool) {
        let [w, d] = self.half.to_array();
        let u = self.metre;
        let r = w.min(d) * 0.41;
        let copper = 0x49847a;
        let stone = 0xd4b288;
        let clock = height - 20.;
        if detail {
            for sign in [-1., 1.] {
                for i in -2..=2 {
                    let x = 0.28 * w * i as f32;
                    self.solid(
                        &mut geo.fire,
                        [x, 23., sign * 0.64 * d],
                        [w * 0.18, 9., 0.5],
                        LIGHT,
                    );
                }
                self.solid(&mut geo.land, [0., clock, sign * r], [r, r, 0.8], stone);
                self.solid(
                    &mut geo.land,
                    [0., clock + 0.15 * r, sign * (r + 0.5)],
                    [0.85, 0.4 * r, 0.5],
                    IRON,
                );
                self.solid(
                    &mut geo.land,
                    [r * 0.17, clock, sign * (r + 0.5)],
                    [0.4 * r, 0.85, 0.5],
                    IRON,
                );
            }
            return;
        }
        let land = &mut geo.land;
        self.solid(
            land,
            [0., (14. + self.base) * 0.5, 0.],
            [w * 2., 14. - self.base, d * 2.],
            MORTAR,
        );
        self.solid(land, [0., 23., 0.], [1.65 * w, 18., 1.28 * d], GLASS);
        for side in [-1., 1.] {
            for i in -3..=3 {
                let x = 0.27 * w * i as f32;
                let z = side * 0.83 * d;
                self.solid(land, [x, 23., z], [2.8, 18., 2.8], stone);
                self.solid(land, [x, 17., z], [3.8, 6., 3.8], STONE);
            }
        }
        self.solid(land, [0., 33., 0.], [w * 1.94, 3., d * 1.94], stone);
        self.solid(land, [0., 35., 0.], [w * 1.90, 2., d * 1.90], copper);
        for x in [-0.69, 0.69] {
            self.solid(land, [x * w, 37., 0.], [w * 0.27, 2.4, d * 1.32], GLASS);
        }
        land.taper(
            self.at(0., 36., 0.),
            r * u,
            r * u,
            (height - 47.) * u,
            8,
            0x8a5843,
        );
        land.taper(
            self.at(0., height - 12., 0.),
            1.22 * r * u,
            1.22 * r * u,
            2. * u,
            8,
            stone,
        );
        land.taper(
            self.at(0., height - 10., 0.),
            1.22 * r * u,
            1.4 * u,
            10. * u,
            8,
            copper,
        );
    }

    fn tower(&self, geo: &mut Geometry, city: City, height: f32, detail: bool) {
        let kind = city.kind;
        if kind == Settlement::Exchange
            && city.finish == Finish::Brick
            && height < 108.
            && self.variant % 3 == 1
        {
            self.exchange_hall(geo, height, detail);
            return;
        }
        let landmark = city.landmark == Some(self.origin.xz());
        let low_roof = city.finish == Finish::Slate;
        let [w, d] = self.half.to_array();
        let v = self.variant;
        let (wall, accent) = match kind {
            Settlement::Exchange => ([0x445268, 0x615562, 0x476667][v % 3], BRONZE),
            Settlement::Port => (0x395865, 0x6d9e95),
            _ => (0x544952, RUST),
        };
        let [masonry, trim, _] = city.finish.palette();
        let (wall, accent) = if city.finish == Finish::Inland {
            (wall, accent)
        } else {
            (mix(wall, masonry, 0.78), trim)
        };
        let cap = if height > 185. || city.finish == Finish::Brick {
            accent
        } else {
            [0x566878, STONE, accent, IRON][(v / 3) % 4]
        };
        // Recess each upper tier, distributing the mechanical floors and
        // the spired top asymmetrically across the block.
        let direction = if v & 1 == 0 { 1. } else { -1. };
        let split = height
            * if low_roof {
                [0.82, 0.59, 0.73, 0.66][(v / 3) % 4]
            } else if city.finish == Finish::Copper {
                [0.41, 0.54, 0.68][v % 3]
            } else {
                [0.45, 0.65, 0.79][v % 3]
            };
        let shift = if low_roof || landmark {
            0.
        } else {
            direction * w * [0.18, 0., 0.28][v % 3]
        };
        let tiers = [
            (0., 14., split, w * 0.76, d * 0.75),
            (
                shift,
                split,
                height,
                w * if low_roof {
                    [0.68, 0.39, 0.55, 0.62][(v / 3) % 4]
                } else {
                    [0.50, 0.60, 0.38][v % 3]
                },
                d * if low_roof {
                    [0.54, 0.70, 0.39, 0.64][(v / 3) % 4]
                } else {
                    [0.55, 0.42, 0.69][v % 3]
                },
            ),
        ];
        let (_, _, _, roof, depth) = tiers[1];
        if !detail {
            self.solid(
                &mut geo.land,
                [0., (14. + self.base) * 0.5, 0.],
                [2. * w, 14. - self.base, 2. * d],
                MORTAR,
            );
            self.solid(
                &mut geo.land,
                [0., 13., 0.],
                [2. * w + 1., 2.2, 2. * d + 1.],
                IRON,
            );
            for (x, lo, hi, r, s) in tiers {
                self.solid(
                    &mut geo.land,
                    [x, (lo + hi) * 0.5, 0.],
                    [2. * r, hi - lo, 2. * s],
                    wall,
                );
                self.solid(
                    &mut geo.land,
                    [x, hi - 1., 0.],
                    [2. * r + 1.5, 2.1, 2. * s + 1.5],
                    cap,
                );
                for side in [-1., 1.] {
                    self.solid(
                        &mut geo.land,
                        [x + side * (r - 1.), (lo + hi) * 0.5, s],
                        [2.6, hi - lo - 0.6, 2.],
                        STONE,
                    );
                }
            }
            let peak = self.at(shift, height + 6., 0.);
            self.solid(
                &mut geo.land,
                [shift, height + 3., 0.],
                [roof * 1.6, 6., depth * 1.6],
                IRON,
            );
            if low_roof {
                // A long clerestory in place of a mast and pyramidal cap.
                self.solid(
                    &mut geo.land,
                    [0., height + 6.6, 0.],
                    [roof * 1.81, 1.6, depth * 1.81],
                    wall,
                );
                for i in -1..=1 {
                    self.solid(
                        &mut geo.land,
                        [0., height + 7.7, depth * 0.51 * i as f32],
                        [roof * 1.39, 0.76, depth * 0.27],
                        trim,
                    );
                }
                return;
            }
            // The largest banks carry beacons. The lower offices have fans
            // and service pylons above their recessed roof terraces.
            if height < 132. && !v.is_multiple_of(3) {
                for side in [-1., 1.] {
                    let foot = self.at(shift + side * 0.4 * roof, height + 6., 0.);
                    let radius = roof.min(depth) * 0.27 * self.metre;
                    if v.is_multiple_of(2) {
                        geo.land
                            .taper(foot, radius, radius, 2.4 * self.metre, 6, 0x7c7776);
                    } else {
                        self.solid(
                            &mut geo.land,
                            [shift + side * 0.46 * roof, height + 9., 0.],
                            [0.38 * roof, 7., 1.2 * depth],
                            cap,
                        );
                    }
                }
                return;
            }
            let spire = match kind {
                _ if landmark => {
                    let r = roof.min(depth) * self.metre;
                    geo.land
                        .taper(peak, r * 1.03, r * 0.61, 16. * self.metre, 8, trim);
                    let lantern = peak + Vec3::Y * 16. * self.metre;
                    geo.land
                        .taper(lantern, r * 0.53, r * 0.53, 5. * self.metre, 8, IRON);
                    for i in 0..8 {
                        let bearing = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                        let at = lantern + point(bearing * r * 0.53, 2.5 * self.metre);
                        geo.fire
                            .block(at, vec3(1.4, 2.6, 1.4) * self.metre, 0xffbe65);
                    }
                    geo.land.taper(
                        lantern + Vec3::Y * 5. * self.metre,
                        r * 0.72,
                        0.,
                        18. * self.metre,
                        8,
                        trim,
                    );
                    44.
                }
                _ if city.landmark.is_some() || city.finish == Finish::Brick => {
                    self.solid(
                        &mut geo.land,
                        [shift, height + 9., 0.],
                        [roof * 1.21, 6., depth * 1.25],
                        trim,
                    );
                    self.solid(
                        &mut geo.land,
                        [shift, height + 14., 0.],
                        [roof * 0.75, 4., depth * 0.86],
                        wall,
                    );
                    13.
                }
                Settlement::Exchange => {
                    // Alternate square copper pyramids with an octagonal
                    // lantern or a low mechanical penthouse.
                    match (v / 2) % 3 {
                        0 => {
                            self.solid(
                                &mut geo.land,
                                [shift, height + 10., 0.],
                                [roof * 1.1, 8., depth * 1.14],
                                wall,
                            );
                            17.
                        }
                        profile => {
                            let octagon = profile == 2;
                            geo.land.taper(
                                peak,
                                roof.min(depth) * 0.81 * self.metre,
                                if octagon {
                                    0.39 * roof.min(depth) * self.metre
                                } else {
                                    1.8 * self.metre
                                },
                                if octagon { 11. } else { 16. } * self.metre,
                                if octagon { 8 } else { 4 },
                                cap,
                            );
                            if octagon { 22. } else { 28. }
                        }
                    }
                }
                Settlement::Port => {
                    geo.land.taper(
                        peak,
                        roof.min(depth) * 0.72 * self.metre,
                        0.,
                        12. * self.metre,
                        8,
                        cap,
                    );
                    16.
                }
                _ => {
                    self.solid(
                        &mut geo.land,
                        [shift, height + 11., 0.],
                        [roof * 0.94, 10., depth],
                        wall,
                    );
                    18.
                }
            };
            geo.land.taper(
                peak,
                1.15 * self.metre,
                0.42 * self.metre,
                spire * self.metre,
                4,
                IRON,
            );
            geo.fire.block(
                peak + Vec3::Y * spire * self.metre,
                Vec3::splat(1.6 * self.metre),
                0xf55839,
            );
            return;
        }
        self.panel(&mut geo.land, self.at(0., 7., d + 0.1), 1.7 * w, 7., GLASS);
        self.solid(&mut geo.land, [0., 8.8, d + 1.4], [0.66 * w, 1.3, 3.8], cap);
        // Metal flashings and louvred service cabinets on the
        // intermediate terrace, out from under the upper floors.
        for side in [-1., 1.] {
            self.solid(
                &mut geo.land,
                [shift, height + 0.85, side * depth],
                [roof * 2.05, 1.45, 0.58],
                cap,
            );
            self.solid(
                &mut geo.land,
                [shift + side * roof, height + 0.85, 0.],
                [0.58, 1.45, 2. * depth],
                cap,
            );
        }
        let gap = w * 0.76 - roof + shift.abs();
        if gap > 6. {
            let x = -direction * (0.76 * w - gap * 0.5);
            for z in [-0.37, 0.28] {
                self.solid(
                    &mut geo.land,
                    [x, split + 1.4, z * d],
                    [gap * 0.64, 2.8, 0.41 * d],
                    IRON,
                );
                for vent in [-0.15, -0.05, 0.05, 0.15] {
                    self.solid(
                        &mut geo.land,
                        [x, split + 2.97, (z + vent) * d],
                        [gap * 0.55, 0.43, 0.063 * d],
                        STONE,
                    );
                }
            }
        }
        // Windows light in groups of adjacent bays, with dark floors between.
        const BAYS: [u8; 11] = [0, 6, 14, 0, 0, 96, 0, 48, 3, 0, 64];
        for (x, lo, hi, r, s) in tiers {
            let floors = ((hi - lo - 2.) / 4.).floor() as usize;
            for floor in 0..floors {
                let y = lo + 2.4 + floor as f32 * 4.;
                let span = r * 1.62;
                // Set the ribbon glazing back from the corner piers. Each
                // aspect has its own pattern of occupied bays.
                for (axis, extent, width, offset) in [
                    (Vec3::Z, s, span, 0),
                    (Vec3::NEG_Z, s, span, 3),
                    (Vec3::X, r, s * 1.65, 6),
                    (Vec3::NEG_X, r, s * 1.65, 9),
                ] {
                    let across = Vec3::Y.cross(axis);
                    let centre = self.at(x, y, 0.) + axis * ((extent + 0.12) * self.metre);
                    let strip = |mesh: &mut Batch, pos: Vec3, width, height, colour| {
                        let half = across * (width * self.metre * 0.5);
                        let rise = Vec3::Y * (height * self.metre * 0.5);
                        mesh.quad(
                            pos - half - rise,
                            pos + half - rise,
                            pos + half + rise,
                            pos - half + rise,
                            colour,
                        );
                    };
                    strip(&mut geo.land, centre, width, 2.55, GLASS);
                    let pattern = BAYS[(floor * (1 + v % 5) + v + offset) % BAYS.len()];
                    for col in 0..7 {
                        if pattern & (1 << col) != 0 {
                            let p = centre
                                + self.metre
                                    * (across * (width * 0.139 * (col as f32 - 3.)) + axis * 0.11);
                            let glass = [0x946342, 0x937860, 0x684f41, 0x8f6740]
                                [(floor + col + offset + v) % 4];
                            strip(&mut geo.fire, p, 2.4, 1.65, glass);
                        }
                    }
                }
            }
        }
    }

    // Storage silos, overhead conveyors and rolling sheds occupy the
    // secondary lots beside the district's main plant.
    fn annex(&self, geo: &mut Geometry, detail: bool) {
        let [w, d] = self.half.to_array();
        let metal = [0x657275, 0x714b47, 0x636474][self.variant % 3];
        if !detail {
            self.plinth(&mut geo.land, 1., IRON);
            self.solid(
                &mut geo.land,
                [0., 9., d * 0.52],
                [1.86 * w, 16., 0.75 * d],
                MORTAR,
            );
            let heights = match (self.variant / 2) % 3 {
                0 => [17., 21., 17., 23.],
                1 => [23., 18., 18., 18.],
                _ => [17., 19., 22., 25.],
            };
            for (n, h) in heights.into_iter().enumerate() {
                let x = (n as f32 - 1.5) * 0.46 * w;
                self.solid(
                    &mut geo.land,
                    [x, h, d * 0.51],
                    [0.44 * w, 2. * (h - 15.), 0.78 * d],
                    metal,
                );
            }
            let u = self.metre;
            if self.variant.is_multiple_of(2) {
                let radius = w.min(d) * 0.29 * u;
                for side in [-0.65, 0., 0.65] {
                    let p = self.at(side * w, 1., -0.46 * d);
                    geo.land.taper(p, radius, radius, 28. * u, 8, 0x948779);
                    geo.land
                        .taper(p + Vec3::Y * 28. * u, radius, 0., 6. * u, 8, metal);
                }
                self.solid(
                    &mut geo.land,
                    [0., 32., -0.46 * d],
                    [1.64 * w, 3., 3.],
                    IRON,
                );
            } else {
                for side in [-1., 1.] {
                    self.solid(
                        &mut geo.land,
                        [side * 0.46 * w, 14., -0.46 * d],
                        [0.72 * w, 26., 0.8 * d],
                        metal,
                    );
                    self.solid(
                        &mut geo.land,
                        [side * 0.46 * w, 28., -0.46 * d],
                        [0.47 * w, 2.3, 0.74 * d],
                        MORTAR,
                    );
                }
                self.solid(
                    &mut geo.land,
                    [0., 20., -0.46 * d],
                    [1.8 * w, 4., 5.],
                    BRONZE,
                );
            }
            return;
        }
        for col in -3..=3 {
            let x = col as f32 * w * 0.25;
            self.panel(
                &mut geo.land,
                self.at(x, 8., d * 0.895 + 0.1),
                0.16 * w,
                12.,
                GLASS,
            );
            if !(self.variant + (col + 3) as usize).is_multiple_of(3) {
                self.panel(
                    &mut geo.fire,
                    self.at(x, 12., d * 0.895 + 0.2),
                    2.,
                    1.5,
                    LIGHT,
                );
            }
        }
    }

    // Both ends seat inside other members. Keep the four visible faces.
    fn girder(&self, mesh: &mut Batch, a: Vec3, b: Vec3, width: f32, colour: u32) {
        let axis = (b - a).normalize();
        let across = axis.cross(Vec3::Y).normalize() * (width * self.metre * 0.5);
        let up = axis.cross(across);
        let corners = [across + up, up - across, -across - up, across - up];
        for i in 0..4 {
            let (l, r) = (corners[i], corners[(i + 1) % 4]);
            mesh.quad(a + l, a + r, b + r, b + l, colour);
        }
    }

    fn frame_paint(&self) -> u32 {
        [RUST, 0x38777e, 0xad673e][(self.variant / 3) % 3]
    }

    // The transfer platform, lock bars and carried boxes must all agree
    // about the height and depth of the same four lanes.
    fn stack(&self, lane: usize) -> (f32, f32, f32, u32) {
        let index = self.variant + lane;
        let x = (lane as f32 - 1.5) * 0.31 * self.half.x;
        let rise = [6., 10., 14.][index % 3];
        let depth = [0.59, 0.72, 0.64, 0.75][index % 4] * self.half.y;
        let paint = [0x92513e, 0x426378, 0x91683b, 0x5b7370][index % 4];
        (x, rise, depth, paint)
    }

    fn gantry(&self, geo: &mut Geometry, height: f32) {
        let [w, d] = self.half.to_array();
        let z = -d * 0.38;
        let plant = &mut geo.land;
        // Both ends are visible when orbiting the yard. Split the taller
        // stacks into two tiers. Keep the entire landing surface clear.
        for lane in 0..4 {
            let (x, rise, depth, paint) = self.stack(lane);
            let tiers = if rise > 8. { 2 } else { 1 };
            let h = rise / tiers as f32;
            for side in [-1., 1.] {
                let face = z + side * depth * 0.5;
                for level in 0..tiers {
                    let y = 2. + (level as f32 + 0.5) * h;
                    let jamb = self.at(x, y, face + side * 0.08);
                    self.panel(plant, jamb, side * 0.235 * w, h - 0.4, tint(paint, 0.51));
                    for leaf in [-1., 1.] {
                        let door = self.at(x + leaf * 0.056 * w, y, face + side * 0.16);
                        self.panel(plant, door, side * 0.104 * w, h - 0.92, tint(paint, 0.91));
                        let bar = self.at(x + leaf * 0.042 * w, y, face + side * 0.24);
                        self.panel(plant, bar, side * 0.36, h - 0.68, 0xafa698);
                    }
                }
                // Shallow ribs on the long sides face out into the gaps.
                for rib in -2..=2 {
                    let p = self.at(
                        x + side * (0.1275 * w + 0.08),
                        2. + rise * 0.5,
                        z + rib as f32 * depth * 0.18,
                    );
                    let a = Vec3::Z * (-side * 0.35 * self.metre);
                    let b = Vec3::Y * ((rise - 1.) * 0.5 * self.metre);
                    plant.quad(
                        p - a - b,
                        p + a - b,
                        p + a + b,
                        p - a + b,
                        tint(paint, 0.71),
                    );
                }
            }
        }
        // Cross-brace the two end frames, leaving the middle lanes open.
        for end in [-1., 1.] {
            let x = end * w * 0.76;
            let foot = height * 0.36;
            self.solid(plant, [x, foot, z], [3., 2.4, d * 0.55], IRON);
            for side in [-1., 1.] {
                let leg = z + side * d * 0.24;
                let opposite = z - side * d * 0.24;
                self.solid(plant, [x, 4., leg], [6., 4., d * 0.19], IRON);
                self.girder(
                    plant,
                    self.at(x, foot, leg),
                    self.at(x, height, opposite),
                    1.6,
                    self.frame_paint(),
                );
                self.girder(
                    plant,
                    self.at(x, height * 0.68, leg),
                    self.at(x * 0.61, height + 1., z + side * d * 0.22),
                    2.3,
                    BRONZE,
                );
            }
        }
    }

    fn furnace(&self, plant: &mut Batch, height: f32, receiving_bay: f32) {
        let [w, d] = self.half.to_array();
        let r = w.min(d) * self.metre;
        let z = -0.32 * d;
        let throat = self.at(-0.4 * w, height + 17., z);
        // Inclined skip lift from the receiving hall to the charge bell.
        let intake = self.at(receiving_bay, 19.6, 0.75 * d);
        let rail = (throat - intake).cross(Vec3::Y).normalize() * (2.6 * self.metre);
        self.girder(plant, intake, throat, 4.5, 0x403c3c);
        for side in [-rail, rail] {
            self.girder(plant, intake + side, throat + side, 1.8, 0xd58b3d);
        }
        // Triangulate the inclined belt from the side of the landing.
        let joint = intake.lerp(throat, 0.44);
        for side in [-1., 1.] {
            self.girder(
                plant,
                self.at(receiving_bay + 0.14 * side * w, 18., 0.39 * d),
                joint,
                1.6,
                BRONZE,
            );
        }
        // A lattice gallery supports the gas main beneath the stacks.
        let gallery = |i: usize, h| self.at(w * (-0.4 + 0.14 * i as f32), height + h, z);
        self.girder(plant, gallery(0, 10.), gallery(8, 10.), 2.4, IRON);
        self.girder(plant, gallery(5, 20.), gallery(8, 20.), 3.4, BRONZE);
        for i in 0..8 {
            let (lo, hi) = if i % 2 == 0 { (10., 20.) } else { (20., 10.) };
            self.girder(plant, gallery(i, lo), gallery(i + 1, hi), 1.6, RUST);
        }
        let bell = |h| self.at(-0.4 * w, h, z);
        for (level, radius) in [(height - 2., 0.49), (height + 24., 0.23)] {
            plant.taper(
                bell(level),
                radius * r,
                radius * r,
                1.5 * self.metre,
                8,
                BRONZE,
            );
        }
        for (x, h) in [(0.37, height + 39.), (0.72, height + 25.)] {
            let lip = |dy| self.at(w * x, h + dy, z);
            plant.taper(lip(-0.8), r * 0.098, r * 0.098, 1.2 * self.metre, 8, STONE);
            plant.taper(
                lip(0.4),
                r * 0.069,
                r * 0.069,
                0.14 * self.metre,
                8,
                0x211e24,
            );
        }
    }

    fn industry(&self, geo: &mut Geometry, kind: Settlement, detail: bool) {
        let [w, d] = self.half.to_array();
        let r = w.min(d);
        let u = self.metre;
        let v = self.variant;
        let height = 42. + (v % 4) as f32 * 5.;
        let port = kind == Settlement::Port;
        let dark = 0x3c3841;
        let plant = &mut geo.land;
        let metal = [0x6e5c56, 0x6b6a6a, 0x83746b][v % 3];
        if !detail {
            self.plinth(plant, 2., 0x534c51);
            // Service hall beneath the loading cranes or in front of the flues.
            self.solid(plant, [0., 10., d * 0.61], [1.76 * w, 16., 0.62 * d], metal);
            self.solid(plant, [0., 18.4, d * 0.61], [1.8 * w, 1.1, 0.65 * d], IRON);
            for n in [-1., 0., 1.] {
                self.solid(
                    plant,
                    [n * w * 0.58, 19.7, d * 0.61],
                    [w * 0.35, 2., d * 0.51],
                    0x848586,
                );
            }
            if port {
                // Cargo gantry straddling a freight apron.
                let z = -d * 0.38;
                for side in [-1., 1.] {
                    for a in [-1., 1.] {
                        self.solid(
                            plant,
                            [side * w * 0.76, height * 0.5, z + a * d * 0.24],
                            [4., height, 4.],
                            self.frame_paint(),
                        );
                    }
                    self.solid(
                        plant,
                        [side * w * 0.76, height, z],
                        [6., 4., d * 0.67],
                        BRONZE,
                    );
                    self.solid(
                        plant,
                        [0., height + 2., z + side * d * 0.22],
                        [w * 1.96, 4.7, 4.],
                        self.frame_paint(),
                    );
                    self.solid(
                        plant,
                        [0., height + 4.8, z + side * d * 0.22],
                        [w * 1.95, 1., 1.5],
                        IRON,
                    );
                }
                for i in 0..4 {
                    let (x, rise, depth, paint) = self.stack(i);
                    self.solid(
                        plant,
                        [x, 2. + rise * 0.5, z],
                        [0.255 * w, rise, depth],
                        paint,
                    );
                }
                // Pair a west lane with an east lane. Lift clear of the
                // tallest stack before travelling over the intervening row.
                let lanes = [[0, 2], [1, 3], [0, 3]][v % 3];
                geo.cranes.push(cranes::Crane {
                    landings: lanes.map(|i| {
                        let (x, rise, ..) = self.stack(i);
                        self.at(x, 2. + rise, z)
                    }),
                    rail: self.origin.y + (height + 5.3) * u,
                    transit: self.origin.y + height * 0.56 * u,
                    cargo: vec3(0.59 * d, 6., 0.24 * w) * u,
                    trolley: vec3(0.75 * d, 6., 0.27 * w) * u,
                });
            } else if kind == Settlement::Exchange {
                // Flared cooling towers above the turbine hall.
                let radius = r * 0.46;
                for sign in [-1., 1.] {
                    let at = |h| self.at(sign * w * 0.49, h, -d * 0.34);
                    let top = height + 12.;
                    plant.taper(
                        at(2.),
                        radius * u,
                        radius * 0.52 * u,
                        (top * 0.72 - 2.) * u,
                        10,
                        MORTAR,
                    );
                    plant.taper(
                        at(top * 0.72),
                        radius * 0.52 * u,
                        radius * 0.65 * u,
                        top * 0.28 * u,
                        10,
                        STONE,
                    );
                    plant.taper(
                        at(top),
                        radius * 0.53 * u,
                        radius * 0.53 * u,
                        0.45 * u,
                        10,
                        0x282632,
                    );
                }
            } else {
                // A bell-shaped furnace with a gas main and paired stacks.
                let hot = |h| self.at(-0.40 * w, h, -0.32 * d);
                plant.taper(
                    hot(2.),
                    0.52 * r * u,
                    0.43 * r * u,
                    (height - 2.) * u,
                    8,
                    metal,
                );
                plant.taper(hot(height), 0.43 * r * u, 0.2 * r * u, 14. * u, 8, IRON);
                plant.taper(
                    hot(height + 14.),
                    0.19 * r * u,
                    0.19 * r * u,
                    12. * u,
                    8,
                    RUST,
                );
                self.solid(
                    plant,
                    [0., height + 21., -0.32 * d],
                    [0.85 * w, 5., 6.],
                    BRONZE,
                );
                for (x, h) in [(0.37, height + 39.), (0.72, height + 25.)] {
                    let flue = |y| self.at(w * x, y, -0.32 * d);
                    plant.taper(flue(2.), 0.15 * r * u, 0.079 * r * u, (h - 2.) * u, 8, dark);
                    let (band, paint) = if v.is_multiple_of(2) {
                        (8., RUST)
                    } else {
                        (13., 0xd9ba8e)
                    };
                    plant.taper(
                        flue(h - band),
                        0.101 * r * u,
                        0.096 * r * u,
                        5. * u,
                        8,
                        paint,
                    );
                    geo.fire.block(
                        flue(h + 0.6) + Vec3::X * (0.077 * r * u),
                        Vec3::splat(1.75 * u),
                        0xff6d3b,
                    );
                }
            }
            geo.fire.block(
                self.at(0., 14.6, 0.92 * d + 0.28),
                Vec3::splat(1.35 * u),
                LIGHT,
            );
            return;
        }
        // Loading doors, transoms and exposed steam pipes.
        for col in -3..=3 {
            let x = col as f32 * 0.24 * w;
            let z = d * 0.92;
            self.panel(plant, self.at(x, 6.8, z + 0.15), 0.16 * w, 9.6, dark);
            self.panel(plant, self.at(x, 14.6, z + 0.17), 0.18 * w, 2.8, GLASS);
            if col == -2 || col == 2 {
                self.panel(&mut geo.fire, self.at(x, 14.6, z + 0.24), 2.3, 2., LIGHT);
            }
        }
        // The lift occupies one roof bay. Glaze the remaining monitors.
        for (bay, n) in [-1., 0., 1.].into_iter().enumerate() {
            if kind == Settlement::Exchange {
                break;
            }
            let x = n * w * 0.58;
            if port && bay == v % 3 {
                // A continuous rooftop motor room with two dark vent grilles.
                self.solid(plant, [x, 22., d * 0.61], [w * 0.24, 2.8, d * 0.42], BRONZE);
                for dz in [0.51, 0.71] {
                    self.solid(plant, [x, 23.6, d * dz], [w * 0.17, 0.53, d * 0.15], IRON);
                }
                continue;
            }
            if kind == Settlement::Steelworks && bay == (v / 3) % 3 {
                self.furnace(plant, height, x);
                continue;
            }
            let glass = [0x456274, 0x496260, 0x2d414c][(v + bay) % 3];
            for row in [-1., 0., 1.] {
                let z = d * (0.61 + row * 0.146);
                let ridge = |side| self.at(x, 24., z + side * d * 0.065);
                let edge = |side, end| self.at(x + side * w * 0.123, 20.7, z + end * d * 0.065);
                for side in [-1., 1.] {
                    plant.quad(
                        edge(side, -side),
                        ridge(-side),
                        ridge(side),
                        edge(side, side),
                        glass,
                    );
                    plant.tri(edge(-side, side), edge(side, side), ridge(side), IRON);
                }
            }
        }
        if port {
            self.gantry(geo, height);
            return;
        }
        for side in [-1., 1.] {
            self.solid(
                plant,
                [0., 8., d * (0.06 + 0.1 * side)],
                [1.8 * w, 2., 2.],
                BRONZE,
            );
            for col in [-2., 0., 2.] {
                self.solid(
                    plant,
                    [col * 0.4 * w, 5., d * (0.06 + 0.1 * side)],
                    [1.8, 6., 1.8],
                    IRON,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_in_does_not_double_the_central_loading_light() {
        let site = Parcel {
            origin: Vec3::ZERO,
            metre: 1.,
            base: -3.,
            half: Vec2::splat(50.),
            variant: 2,
        };
        let mut detail = Geometry::default();
        site.industry(&mut detail, Settlement::Steelworks, true);
        // The lamp over the middle door already lives in the distant mesh.
        assert!(
            detail
                .fire
                .points
                .iter()
                .map(|&p| Vec3::from(p))
                .all(|p| p.z < 45. || p.x.abs() > 5.)
        );
    }

    #[test]
    fn steep_mill_foundations_step_back_before_the_working_deck() {
        let site = Parcel {
            origin: Vec3::ZERO,
            metre: 1.,
            base: -30.,
            half: vec2(52., 40.),
            variant: 2,
        };
        for annex in [false, true] {
            let mut g = Geometry::default();
            if annex {
                site.annex(&mut g, false);
            } else {
                site.industry(&mut g, Settlement::Steelworks, false);
            }
            // A level ledge between the foundation toe and the floor, on
            // both long sides of the pad, survives at district scale.
            for sign in [-1., 1.] {
                let ledge = g.land.points.as_chunks::<3>().0.iter().any(|tri| {
                    let [a, b, c] = tri.map(Vec3::from);
                    (-26. ..-3.).contains(&a.y)
                        && a.y == b.y
                        && c.y == b.y
                        && (b - a).cross(c - a).y > 1.
                        && [a, b, c].iter().all(|p| sign * p.x > 0.9 * site.half.x)
                });
                assert!(ledge, "missing setback on side {sign}, annex {annex}");
            }
        }
    }

    #[test]
    fn basement_services_follow_all_three_exposed_sides_of_the_pad() {
        let b = Board::new(2);
        let p = vec2(-8., -2.);
        let site = Parcel {
            origin: point(p, b.surface(p) + 30. / b.scale),
            metre: b.scale.recip(),
            base: -42.,
            half: vec2(44., 53.),
            variant: 2,
        };
        let mut land = Batch::default();
        site.access(&b, &mut land, 2., 6.);
        assert!(
            land.points.iter().copied().map(Vec3::from).any(|vertex| {
                let v = (vertex - site.origin) * b.scale;
                v.y > 3. && (v.z - site.half.y).abs() < 0.8
            }),
            "unguarded edge beside the upper loading bays"
        );
        for face in [Vec2::X, -Vec2::X, -Vec2::Y] {
            let outer = site.half.dot(face.abs());
            let service = land.points.iter().copied().map(Vec3::from).any(|vertex| {
                let v = (vertex - site.origin) * b.scale;
                v.y < -3.
                    && (v.xz().dot(face) - outer).abs() < 4.
                    && v.xz().dot(face.perp()).abs() < 0.5 * site.half.dot(face.perp().abs())
            });
            assert!(service, "blank retaining wall facing {face:?}");
        }
    }

    #[test]
    fn service_ramp_stops_before_the_next_row_of_buttresses() {
        let b = Board::new(2);
        let block = Block {
            kind: b'i',
            centre: Vec2::ZERO,
            edge: [Vec2::ZERO; 4],
            size: Vec2::splat(198. / b.scale),
        };
        // Two rows can leave less than five metres between buildings.
        // A tile boundary here isolates the first row in the detail mesh.
        let next = block
            .metropolitan_lots(b.scale, 0, Settlement::Steelworks)
            .nth(2)
            .unwrap();
        let limit = next.centre.y * b.scale - next.half.y - 2.;
        let mut g = Geometry::default();
        b.metropolis(
            &mut g,
            &block,
            City::sample(Settlement::Steelworks),
            0,
            false,
            Some(IVec2::splat(-1)),
        );
        let far = g
            .land
            .points
            .iter()
            .map(|v| v[2] * b.scale)
            .reduce(f32::max)
            .unwrap();
        assert!(
            far < limit,
            "ramp extends to {far} m past the {limit} m limit"
        );
    }

    #[test]
    fn elevated_loading_bays_connect_to_the_sidewalk() {
        let b = Board::new(2);
        let centre = vec2(-8.1, -2.);
        let block = Block {
            centre,
            kind: b'i',
            edge: [centre; 4],
            size: vec2(126., 130.) / b.scale,
        };
        let lot = block
            .metropolitan_lots(b.scale, 2, Settlement::Steelworks)
            .next()
            .unwrap();
        let mut g = Geometry::default();
        b.metropolis(
            &mut g,
            &block,
            City::sample(Settlement::Steelworks),
            2,
            false,
            Some((lot.centre * 0.5).floor().as_ivec2()),
        );
        let approach = g
            .land
            .points
            .iter()
            .copied()
            .map(Vec3::from)
            .filter(|v| (v.z - lot.centre.y) * b.scale > lot.half.y + 1.)
            .map(|v| (v.y - b.surface(v.xz())) * b.scale)
            .collect::<Vec<_>>();
        assert!(approach.iter().any(|y| (0.5..1.2).contains(y)));
        assert!(approach.iter().any(|&y| y > 2.));
    }

    #[test]
    fn industrial_quarters_mix_distinct_rooflines_within_each_district() {
        for map in [2, 3] {
            let b = Board::new(map);
            for (id, city) in b.map.buildings.iter().enumerate() {
                if !city.settlement.is_city() {
                    continue;
                }
                let mut profiles = std::collections::HashSet::new();
                for (index, block) in b.layout(id).blocks.iter().enumerate() {
                    if block.kind != b'i' {
                        continue;
                    }
                    let seed = id * 41 + index;
                    let mut g = Geometry::default();
                    b.metropolis(
                        &mut g,
                        block,
                        City::sample(city.settlement),
                        seed,
                        false,
                        None,
                    );
                    for lot in block
                        .metropolitan_lots(b.scale, seed, city.settlement)
                        .filter(|l| !l.annex)
                    {
                        // Compare footprints of the upper structures, independent
                        // of terrain elevation or the absolute stack height.
                        let mut roof = [f32::NEG_INFINITY; 16];
                        for &p in &g.land.points {
                            let p = Vec3::from(p);
                            let t = (p.xz() - lot.centre) * b.scale / lot.half;
                            if t.abs().max_element() <= 1.01 {
                                let bin = |x: f32| ((x + 1.) * 2.).clamp(0., 3.) as usize;
                                let cell = &mut roof[bin(t.y) * 4 + bin(t.x)];
                                *cell = cell.max(p.y);
                            }
                        }
                        let peak = roof.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        profiles.insert(roof.map(|h| (peak - h) * b.scale <= 21.));
                    }
                }
                assert!(
                    profiles.len() >= 3,
                    "map {map}, city {id} has only {profiles:?}"
                );
            }
        }
    }

    #[test]
    fn alternating_mill_stacks_have_different_band_heights() {
        let bands = |variant| {
            let site = Parcel {
                metre: 1.,
                origin: Vec3::ZERO,
                base: -1.,
                half: vec2(55., 45.),
                variant,
            };
            let mut g = Geometry::default();
            site.industry(&mut g, Settlement::Steelworks, false);
            let top = 42. + (variant % 4) as f32 * 5. + 39.;
            g.land
                .points
                .iter()
                .filter(|p| p[0] > 14. && p[0] < 26. && (top - p[1]) < 16.)
                .map(|p| (top - p[1]).round() as i32)
                .min_by_key(|dy| (dy - 11).abs())
        };
        assert_ne!(bands(0), bands(1));
    }

    #[test]
    fn steelworks_have_an_inclined_lift_and_a_lip_on_each_stack() {
        let site = Parcel {
            metre: 1.,
            origin: Vec3::ZERO,
            base: -1.,
            half: vec2(55., 45.),
            variant: 0,
        };
        let mut geo = Geometry::default();
        site.industry(&mut geo, Settlement::Steelworks, true);
        let points = &geo.land.points;
        for (x, height) in [(0.37, 81.), (0.72, 67.)] {
            let centre = site.at(x * site.half.x, height, -0.32 * site.half.y);
            assert!(
                points.iter().any(|&p| {
                    let offset = Vec3::from(p) - centre;
                    offset.y > 0. && offset.xz().length() < 5.
                }),
                "bare flue at {x}"
            );
        }
        assert!(
            points.as_chunks::<3>().0.iter().any(|face| {
                let [a, b, c] = face.map(Vec3::from);
                [b, c]
                    .iter()
                    .any(|q| (q.y - a.y).abs() > 20. && q.xz().distance(a.xz()) > 12.)
            }),
            "no feed to the furnace"
        );
        assert!(points.len() / 3 <= 500);
    }

    #[test]
    fn gantry_frame_does_not_keep_a_second_frozen_carriage() {
        let site = Parcel {
            metre: 1.,
            origin: Vec3::ZERO,
            base: -1.,
            half: vec2(55., 45.),
            variant: 0,
        };
        for detail in [false, true] {
            let mut geo = Geometry::default();
            site.industry(&mut geo, Settlement::Port, detail);
            assert!(geo.land.points.iter().all(|p| p[1] < 48.));
        }
    }

    #[test]
    fn port_hoists_travel_between_container_lanes_with_their_trolleys() {
        let mut lanes = std::collections::HashSet::new();
        for variant in 0..8 {
            let site = Parcel {
                metre: 1.,
                origin: Vec3::ZERO,
                base: -1.,
                half: vec2(55., 45.),
                variant,
            };
            let mut yard = Geometry::default();
            let mut rigging = Geometry::default();
            site.industry(&mut yard, Settlement::Port, false);
            site.industry(&mut rigging, Settlement::Port, true);
            assert_eq!(yard.cranes.len(), 1);
            assert!(rigging.cranes.is_empty());
            let crane = yard.cranes[0];
            assert!(crane.transit > 16. + 5.);
            for p in crane.landings {
                let lane = p.x / (site.half.x * 0.31) + 1.5;
                assert!((lane - lane.round()).abs() < 0.01);
                lanes.insert(lane.round() as i32);
                assert!(
                    yard.land.points.iter().any(|&[x, y, z]| {
                        (x - p.x).abs() < 0.14 * site.half.x
                            && (y - p.y).abs() < 0.01
                            && (z - p.z).abs() >= crane.cargo.x * 0.5
                    }),
                    "no supporting stack at {p}"
                );
            }
            // The lane doors must read from either side of the gantry,
            // with no protrusions on the landing plane.
            for i in 0..4 {
                let (x, rise, depth, _) = site.stack(i);
                let roof = 2. + rise;
                for end in [-1., 1.] {
                    let face = -0.38 * site.half.y + end * depth * 0.5;
                    assert!(
                        rigging.land.points.iter().any(|&[a, h, z]| {
                            (x - a).abs() < 0.1 * site.half.x
                                && h > 2.
                                && h < roof
                                && (0.05..0.35).contains(&((z - face) * end))
                        }),
                        "missing door on stack {i} facing {end}"
                    );
                }
            }
            assert!(
                rigging.land.points.len() / 3 <= 500,
                "{} triangles",
                rigging.land.points.len() / 3
            );
        }
        assert_eq!(lanes.len(), 4);
    }

    #[test]
    fn bank_beacons_have_several_roof_profiles_at_the_same_height() {
        let mut profiles = std::collections::HashSet::new();
        for variant in 0..12 {
            let site = Parcel {
                metre: 1.,
                origin: Vec3::ZERO,
                base: -1.,
                half: vec2(30., 24.),
                variant,
            };
            let mut g = Geometry::default();
            site.tower(&mut g, City::sample(Settlement::Exchange), 156., false);
            profiles.insert(g.land.points.iter().filter(|v| v[1] > 164.).count());
        }
        assert!(profiles.len() >= 3);
    }

    #[test]
    fn slate_offices_have_individual_setbacks_under_the_clerestory() {
        let mut roofs = std::collections::BTreeSet::new();
        for variant in 0..12 {
            let parcel = Parcel {
                origin: Vec3::ZERO,
                base: -1.,
                metre: 1.,
                half: vec2(30., 23.),
                variant,
            };
            let city = City {
                finish: Finish::Slate,
                ..City::sample(Settlement::Exchange)
            };
            let mut geo = Geometry::default();
            parcel.tower(&mut geo, city, 150., false);
            let extents = geo
                .land
                .points
                .iter()
                .filter(|p| p[1] > 145.)
                .map(|p| Vec3::from(*p).xz().abs())
                .fold(Vec2::ZERO, Vec2::max);
            roofs.insert(extents.round().as_ivec2().to_array());
        }
        assert!(
            roofs.len() >= 3,
            "repeated upper tier dimensions: {roofs:?}"
        );
    }

    #[test]
    fn office_glazing_wraps_around_to_the_opposite_player() {
        let site = Parcel {
            metre: 1.,
            origin: Vec3::ZERO,
            base: -1.,
            half: vec2(30., 24.),
            variant: 4,
        };
        let mut geo = Geometry::default();
        site.tower(&mut geo, City::sample(Settlement::Exchange), 156., true);
        for side in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let extent = (site.half * vec2(0.76, 0.75)).dot(side.abs());
            let bays = geo
                .land
                .points
                .iter()
                .filter(|&&[x, y, z]| (16.0..88.).contains(&y) && vec2(x, z).dot(side) > extent)
                .count();
            assert!(bays > 24, "missing window bands facing {side}");
        }
    }

    #[test]
    fn skyline_and_industry_differ_in_height_and_stay_inside_the_paved_block() {
        for b in [Board::new(0), Board::new(4)] {
            let centre = vec2(1., 1.);
            for kind in *b"xi" {
                for city in [
                    Settlement::Exchange,
                    Settlement::Steelworks,
                    Settlement::Port,
                ] {
                    for size in [vec2(121., 148.), vec2(312., 246.), vec2(470., 370.)] {
                        let block = Block {
                            centre,
                            kind,
                            edge: [centre; 4],
                            size: size / b.scale,
                        };
                        for (ruined, detail) in
                            [(false, None), (true, None), (false, Some(IVec2::ZERO))]
                        {
                            let mut geo = Geometry::default();
                            b.metropolis(&mut geo, &block, City::sample(city), 9, ruined, detail);
                            assert!(!geo.land.points.is_empty());
                            assert_eq!(geo.fire.points.is_empty(), ruined);
                            let mut peak = 0_f32;
                            for &p in geo.land.points.iter().chain(&geo.fire.points) {
                                let pos = Vec3::from(p);
                                let radius = (pos.xz() - centre).abs() * b.scale;
                                assert!(
                                    (radius + Vec2::splat(9.)).cmplt(size * 0.5).all(),
                                    "{radius} outside {size}"
                                );
                                peak = peak.max((pos.y - b.surface(pos.xz())) * b.scale);
                            }
                            if detail.is_none() {
                                let tris = (geo.land.points.len() + geo.fire.points.len()) / 3;
                                assert!(tris <= 1300, "{tris} triangles");
                                if ruined {
                                    assert!(
                                        peak < 40.,
                                        "{} {city:?} {kind} {size} {peak} m",
                                        b.map.name
                                    );
                                } else if kind == b'x' {
                                    assert!((120. ..=300.).contains(&peak), "{peak} m");
                                } else {
                                    assert!((35. ..=145.).contains(&peak), "{peak} m");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn built_city_blocks_keep_towers_in_the_office_quarter_and_clear_of_roads() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        for id in 0..board.map.buildings.len() {
            let town = board.map.buildings[id].settlement;
            let mut peak = [0_f32; 2];
            let layout = board.layout(id);
            let city = City::new(&board.map.buildings[id], &layout.blocks, board.scale, id);
            for (n, block) in layout.blocks.iter().enumerate() {
                if !matches!(block.kind, b'x' | b'i') {
                    continue;
                }
                assert!(town.is_city());
                let mut g = Geometry::default();
                board.metropolis(&mut g, block, city, id * 41 + n, false, None);
                let tri = (g.land.points.len() + g.fire.points.len()) / 3;
                let mut high = 0_f32;
                for &p in g.land.points.iter().chain(&g.fire.points) {
                    let pos = Vec3::from(p);
                    assert!(pos.is_finite());
                    let margin = ((block.size * 0.5 - (pos.xz() - block.centre).abs())
                        * board.scale)
                        .min_element();
                    assert!(margin > 10.);
                    high = high.max((pos.y - board.surface(pos.xz())) * board.scale);
                }
                assert!(tri < 1300);
                let style = usize::from(block.kind == b'i');
                peak[style] = peak[style].max(high);
            }
            if town.is_city() {
                assert!(
                    peak[0] > 130. && peak[1] > 35. && peak[0] > peak[1],
                    "{peak:?}"
                );
            }
        }
    }
}

#[test]
fn ruined_city_blocks_remain_low_even_on_hillsides() {
    for index in 0..maps::COUNT {
        let board = Board::new(index);
        let mut highest: f32 = 0.;
        for (id, site) in board
            .map
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, site)| site.settlement.is_city())
        {
            for (n, block) in board.layout(id).blocks.iter().enumerate() {
                if !matches!(block.kind, b'x' | b'i') {
                    continue;
                }
                let mut geo = Geometry::default();
                board.metropolis(
                    &mut geo,
                    block,
                    City::sample(site.settlement),
                    id * 41 + n,
                    true,
                    None,
                );
                for &[x, y, z] in &geo.land.points {
                    highest = highest.max((y - board.surface(vec2(x, z))) * board.scale);
                }
            }
        }
        assert!(
            highest < 40.,
            "{} hillside rubble rises {highest} m",
            board.map.name
        );
    }
}

#[test]
fn regent_exchange_has_a_low_public_arcade_below_the_clock_drum() {
    let hall = Parcel {
        metre: 1.,
        origin: Vec3::ZERO,
        base: -1.,
        half: vec2(36., 32.),
        variant: 7,
    };
    let city = City {
        finish: Finish::Brick,
        ..City::sample(Settlement::Exchange)
    };
    let mut geo = Geometry::default();
    hall.tower(&mut geo, city, 93., false);
    let mut columns = std::collections::HashSet::new();
    for [x, y, z] in geo.land.points {
        if z > 24. && (16. ..33.).contains(&y) {
            columns.insert(x.round() as i32);
        }
    }
    assert!(columns.len() >= 10, "missing colonnade {columns:?}");
}
