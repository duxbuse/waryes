//! Dense office blocks and industrial plants. Each building has a level
//! podium set into its own sloping parcel and independent health.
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
        kind: Settlement,
        seed: usize,
        ruined: bool,
        detail: Option<IVec2>,
    ) {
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
            if block.kind == b'x' {
                site.tower(geo, kind, height, detail.is_some());
            } else if annex {
                site.annex(geo, detail.is_some());
            } else {
                site.industry(geo, kind, detail.is_some());
            }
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

    fn tower(&self, geo: &mut Geometry, kind: Settlement, height: f32, detail: bool) {
        let [w, d] = self.half.to_array();
        let v = self.variant;
        let (wall, accent) = match kind {
            Settlement::Exchange => ([0x445268, 0x615562, 0x476667][v % 3], BRONZE),
            Settlement::Port => (0x395865, 0x6d9e95),
            _ => (0x544952, RUST),
        };
        let cap = if height > 185. {
            accent
        } else {
            [0x566878, STONE, accent, IRON][(v / 3) % 4]
        };
        // Recess each upper tier, distributing the mechanical floors and
        // the spired top asymmetrically across the block.
        let direction = if v & 1 == 0 { 1. } else { -1. };
        let split = height * [0.45, 0.65, 0.79][v % 3];
        let shift = direction * w * [0.18, 0., 0.28][v % 3];
        let tiers = [
            (0., 14., split, w * 0.76, d * 0.75),
            (
                shift,
                split,
                height,
                w * [0.50, 0.60, 0.38][v % 3],
                d * [0.55, 0.42, 0.69][v % 3],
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
                Settlement::Exchange => {
                    geo.land.taper(
                        peak,
                        roof.min(depth) * 0.85 * self.metre,
                        1.8 * self.metre,
                        16. * self.metre,
                        4,
                        cap,
                    );
                    28.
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
        // Windows light in groups of adjacent bays, with dark floors between.
        const BAYS: [u8; 11] = [0, 6, 14, 0, 0, 96, 0, 48, 3, 0, 64];
        for (x, lo, hi, r, s) in tiers {
            let floors = ((hi - lo - 2.) / 4.).floor() as usize;
            for floor in 0..floors {
                let y = lo + 2.4 + floor as f32 * 4.;
                let span = r * 1.62;
                self.panel(&mut geo.land, self.at(x, y, s + 0.12), span, 2.5, GLASS);
                let pattern = BAYS[(floor * (1 + v % 5) + v) % BAYS.len()];
                for col in 0..7 {
                    if pattern & (1 << col) != 0 {
                        let p = self.at(x + span * 0.139 * (col as f32 - 3.), y, s + 0.23);
                        self.panel(&mut geo.fire, p, 2., 1.65, LIGHT);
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
            let bottom = self.base;
            self.solid(
                &mut geo.land,
                [0., (bottom + 1.) * 0.5, 0.],
                [2. * w, 1. - bottom, 2. * d],
                IRON,
            );
            self.solid(
                &mut geo.land,
                [0., 9., d * 0.52],
                [1.86 * w, 16., 0.75 * d],
                MORTAR,
            );
            for (n, h) in [17., 21., 17., 23.].into_iter().enumerate() {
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
            self.panel(
                &mut geo.fire,
                self.at(x, 12., d * 0.895 + 0.2),
                2.,
                1.5,
                LIGHT,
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
            self.solid(
                plant,
                [0., (self.base + 2.) * 0.5, 0.],
                [w * 2., 2. - self.base, d * 2.],
                0x534c51,
            );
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
                            RUST,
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
                        RUST,
                    );
                }
                self.solid(
                    plant,
                    [-w * 0.29, height + 4., z],
                    [10., 6., d * 0.60],
                    BRONZE,
                );
                self.solid(
                    plant,
                    [-w * 0.29, height - 3., z + 0.33 * d],
                    [6., 6., 6.],
                    STONE,
                );
                for i in 0..4 {
                    let paint = [0x92513e, 0x426378, 0x91683b, 0x5b7370][(i + v) % 4];
                    let x = (i as f32 - 1.5) * 0.31 * w;
                    self.solid(plant, [x, 5., z], [0.27 * w, 6., 0.76 * d], paint);
                }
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
                    plant.taper(flue(h - 8.), 0.096 * r * u, 0.096 * r * u, 5. * u, 8, RUST);
                    geo.fire.block(flue(h), Vec3::splat(1.75 * u), 0xff6d3b);
                }
            }
            geo.fire
                .block(self.at(0., 16., 0.93 * d), Vec3::splat(1.35 * u), LIGHT);
            return;
        }
        // Loading doors, transoms and exposed steam pipes.
        for col in -3..=3 {
            let x = col as f32 * 0.24 * w;
            let z = d * 0.92;
            self.panel(plant, self.at(x, 6.8, z + 0.15), 0.16 * w, 9.6, dark);
            self.panel(plant, self.at(x, 14.6, z + 0.17), 0.18 * w, 2.8, GLASS);
            if col % 2 == 0 {
                self.panel(&mut geo.fire, self.at(x, 14.6, z + 0.24), 2.3, 2., LIGHT);
            }
        }
        for side in [-1., 1.] {
            self.solid(
                plant,
                [0., 8., d * (0.06 + 0.1 * side)],
                [1.8 * w, 2., 2.],
                BRONZE,
            );
            for col in -2..=2 {
                self.solid(
                    plant,
                    [col as f32 * 0.4 * w, 5., d * (0.06 + 0.1 * side)],
                    [1.8, 6., 1.8],
                    IRON,
                );
            }
        }
        if port {
            for dx in [-3., 3.] {
                self.solid(
                    plant,
                    [-0.29 * w + dx, height - 11., -0.38 * d],
                    [0.48, 25., 0.48],
                    IRON,
                );
            }
            self.solid(
                plant,
                [-0.29 * w, height - 23., -0.38 * d],
                [11., 2.2, 3.],
                BRONZE,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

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
                            b.metropolis(&mut geo, &block, city, 9, ruined, detail);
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
            for (n, block) in board.layout(id).blocks.iter().enumerate() {
                if !matches!(block.kind, b'x' | b'i') {
                    continue;
                }
                assert!(town.is_city());
                let mut g = Geometry::default();
                board.metropolis(&mut g, block, town, id * 41 + n, false, None);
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
                board.metropolis(&mut geo, block, site.settlement, id * 41 + n, true, None);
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
