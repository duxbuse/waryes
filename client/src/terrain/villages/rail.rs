//! The city’s southern street runs across a double track between the
//! passenger concourse and the freight ladder. Coordinates are metres
//! from the level crossing. The surrounding landscape can slope sharply.
use super::*;
use maps::districts::station;

const BALLAST: u32 = 0x2e2c34;
const STEEL: u32 = 0xbcae97;
const COPPER: u32 = 0x43716e;
const OXIDE: u32 = 0x9c5141;
const GOLD: u32 = 0xc39152;

struct Yard<'a> {
    board: &'a Board,
    crossing: Vec2,
    tile: Option<IVec2>,
}

impl Board {
    pub(super) fn railyard(
        &self,
        geo: &mut Geometry,
        id: usize,
        ruined: bool,
        detail: Option<IVec2>,
    ) {
        let kind = self.map.buildings[id].settlement;
        if !kind.is_city() || (ruined && detail.is_some()) {
            return;
        }
        let site = &self.map.buildings[id];
        let [w, d] = site.size;
        let yard = Yard {
            board: self,
            crossing: (Vec2::from(site.pos) + vec2(-w / 14., d * 3. / 7.)) / self.scale,
            tile: detail,
        };
        let west = -3. * w / 7. + 22.;
        let east = 4. * w / 7. - 22.;
        let depth = d / 14. - 8.;
        if detail.is_none() {
            for (l, r) in [(west, -9.), (9., east)] {
                yard.strip(
                    &mut geo.land,
                    [l, 0., r, 0.],
                    depth * 2.,
                    0.29,
                    if ruined { BALLAST } else { 0x544f51 },
                );
                yard.strip(
                    &mut geo.land,
                    [l, -depth + 6., r, -depth + 6.],
                    10.,
                    0.48,
                    IRON,
                );
                yard.strip(
                    &mut geo.land,
                    [l, depth - 6., r, depth - 6.],
                    10.,
                    0.48,
                    IRON,
                );
            }
        }
        // Sidings branch from the running lines well clear of the crossing.
        for z in [-16., 4.] {
            yard.track(&mut geo.land, [west + 8., z, east - 8., z]);
        }
        for (end, x, z, split) in [
            (west, -80., 4., 28.),
            (west, -338., 28., 52.),
            (east, 55., -16., -40.),
            (east, 288., -40., -64.),
            (east, 72., 4., 28.),
            (east, 305., 28., 52.),
        ] {
            let sign = end.signum();
            let turn = x + sign * 188.;
            let stop = end - sign * 42.;
            yard.track(&mut geo.land, [x, z, turn, split]);
            yard.track(&mut geo.land, [turn, split, stop, split]);
            if detail.is_none() {
                yard.build(&mut geo.land, [stop, split], [1.5, 4.], [0., 1.8], OXIDE);
            }
        }
        if ruined {
            for (x, z) in [
                (-223., -53.),
                (-87., -46.),
                (432., 33.),
                (east - 170., -85.),
            ] {
                yard.build(&mut geo.land, [x, z], [63., 21.], [-1., 3.], IRON);
                yard.build(&mut geo.land, [x - 10., z], [32., 17.], [3., 5.], 0x634947);
            }
            return;
        }

        yard.station(geo, kind, west, Finish::new(site.name));
        yard.freight(geo, kind, east);
        if detail.is_none() {
            // The through shed opens onto the line to the next station.
            // Only a terminus gets a solid back wall.
            let exits = railway(self.id)
                .stops
                .iter()
                .find(|s| s.id == id)
                .expect("city station")
                .linked;
            for (x, dir) in [(west, 1.), (east, -1.)] {
                for z in [-16., 4.] {
                    if !exits[usize::from(dir < 0.)] {
                        yard.build(
                            &mut geo.land,
                            [x + dir * 6., z],
                            [8., 17.],
                            [-1., 11.],
                            IRON,
                        );
                    }
                    for side in [-1., 1.] {
                        yard.build(
                            &mut geo.land,
                            [x + dir * 54., z + side * 8.],
                            [104., 1.8],
                            [-1., 10.],
                            STONE,
                        );
                    }
                    yard.build(
                        &mut geo.land,
                        [x + dir * 54., z],
                        [108., 19.],
                        [10., 12.],
                        COPPER,
                    );
                }
            }
            for (x, z, width) in station::west_sheds(west) {
                yard.build(&mut geo.land, [x, z], [width - 12., 24.], [-1., 12.], STONE);
                yard.build(
                    &mut geo.land,
                    [x, z],
                    [width - 10., 26.],
                    [12., 14.],
                    self.paint.roof,
                );
                yard.build(&mut geo.land, [x, z], [width - 25., 6.], [14., 15.], MORTAR);
            }
            for (x, z) in [(-13., -23.), (13., 11.)] {
                yard.build(&mut geo.land, [x, z], [0.65, 0.65], [-1., 6.], IRON);
                yard.build(&mut geo.fire, [x, z], [1.4, 1.4], [5.5, 6.5], 0xff714a);
            }
        }
    }
}

impl Yard<'_> {
    fn pos(&self, x: f32, z: f32) -> Vec2 {
        self.crossing + vec2(x, z) / self.board.scale
    }

    fn owns(&self, x: f32, z: f32) -> bool {
        self.tile
            .is_none_or(|tile| (self.pos(x, z) * 0.5).floor().as_ivec2() == tile)
    }

    // Each corner follows the gradient independently. Long rows of wagons
    // and viaducts keep the same clearance from the tracks on both slopes.
    fn build(
        &self,
        mesh: &mut Batch,
        [x, z]: [f32; 2],
        [w, d]: [f32; 2],
        [bottom, top]: [f32; 2],
        shade: u32,
    ) {
        // All pieces of a damaged shed drop to its foundation.
        let collapsed = self.board.ruined_at(self.pos(x, z)) && top > 2.;
        if collapsed && bottom > 0. {
            return;
        }
        let (top, shade) = if collapsed { (1.8, IRON) } else { (top, shade) };
        let u = self.board.scale.recip();
        let [a, b, c, d] = [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)].map(|(i, j)| {
            let p = self.pos(x + i * w, z + j * d);
            point(p, self.board.surface(p) + top * u)
        });
        let down = Vec3::Y * ((top - bottom) * u);
        for (l, r) in [(a, b), (b, c), (c, d), (d, a)] {
            mesh.quad(l - down, r - down, r, l, shade);
        }
        let roof = mesh.points.len();
        mesh.quad(a, b, c, d, shade);
        // Keep rolling stock, rails and narrow steelwork clear of snow.
        if w >= 6. && a.distance(b) >= 5. * u && top >= 10. {
            mesh.architecture(roof, self.board.id);
        }
    }

    fn strip(&self, mesh: &mut Batch, [x, z, y, q]: [f32; 4], width: f32, lift: f32, paint: u32) {
        let a = self.pos(x, z);
        let b = self.pos(y, q);
        let n = (b - a).normalize().perp() * (0.5 * width / self.board.scale);
        self.board
            .drape(mesh, [a - n, a + n, b + n, b - n], lift, paint);
    }

    fn track(&self, mesh: &mut Batch, [x, z, y, q]: [f32; 4]) {
        let delta = vec2(y - x, q - z);
        let n = delta.normalize().perp();
        if self.tile.is_none() {
            self.strip(mesh, [x, z, y, q], 5.6, 0.45, BALLAST);
            for side in [-0.72, 0.72] {
                let d = n * side;
                self.strip(
                    mesh,
                    [x + d.x, z + d.y, y + d.x, q + d.y],
                    0.22,
                    0.76,
                    STEEL,
                );
            }
        } else {
            let dir = delta.normalize();
            for i in 0..(delta.length() / 1.6) as i32 {
                let p = vec2(x, z) + dir * (i as f32 * 1.6);
                if p.x.abs() > 9. && self.owns(p.x, p.y) {
                    let a = self.pos(p.x, p.y);
                    let side = n * (1.4 / self.board.scale);
                    let step = dir * (0.16 / self.board.scale);
                    let [a, b, c, d] = [
                        a - side - step,
                        a + side - step,
                        a + side + step,
                        a - side + step,
                    ]
                    .map(|s| point(s, self.board.surface(s) + 0.57 / self.board.scale));
                    mesh.quad(a, b, c, d, 0x7b675b);
                }
            }
        }
    }

    fn station(&self, g: &mut Geometry, kind: Settlement, west: f32, finish: Finish) {
        let passenger = kind == Settlement::Exchange;
        let half = station::hall_half_width(kind);
        let base = if passenger { COPPER } else { OXIDE };
        let roof = mix(base, finish.palette()[1], 0.88);
        let x = -235.;
        let z = -50.;
        let land = &mut g.land;
        if self.tile.is_none() {
            // A footbridge links the concourse, island platform and car park.
            self.strip(land, [x - 174., 84., x + 174., 84.], 29., 0.8, IRON);
            self.strip(land, [x + 174., 84., -7., 84.], 10., 0.8, IRON);
            self.build(land, [x, 25.], [8., 116.], [11., 14.], roof);
            for y in [-30., -6., 76.] {
                self.build(land, [x, y], [7., 7.], [-1., 15.], STONE);
                self.build(land, [x, y], [8., 8.], [15., 16.], roof);
            }
            self.strip(land, [x - 199., -49., x + 199., -49.], 56., 1.3, STONE);
            self.strip(land, [x - 188., -6., x + 188., -6.], 12., 1.3, STONE);
            for y in [-6., -30.] {
                self.build(land, [x, y], [300., 10.], [7., 8.3], roof);
                self.build(land, [x, y], [290., 3.], [8.3, 9.], 0x6f898d);
                for i in -8..=8 {
                    self.build(land, [x + 18. * i as f32, y], [1.2, 1.2], [0., 7.], IRON);
                }
            }
            self.build(land, [x, z], [half * 2., 29.], [0., 18.], 0x9b8474);
            self.build(land, [x, z], [half * 2. + 4., 33.], [18., 20.], roof);
            for i in -1..=1 {
                let x = x + i as f32 * (half - 11.);
                self.build(land, [x, z], [32., 41.], [0., 24.], MORTAR);
                self.build(land, [x, z], [34., 43.], [24., 27.], roof);
                self.build(land, [x, z], [13., 34.], [27., 29.], 0x5e717c);
            }
            if passenger && !self.board.ruined_at(self.pos(x, z)) {
                self.build(land, [x, z], [16., 16.], [28., 50.], STONE);
                self.build(land, [x, z], [19., 19.], [47., 49.], IRON);
                let p = self.pos(x, z);
                land.taper(
                    point(p, self.board.surface(p) + 50. / self.board.scale),
                    12. / self.board.scale,
                    0.,
                    18. / self.board.scale,
                    4,
                    roof,
                );
                self.build(&mut g.fire, [x, z + 8.2], [2., 1.], [41., 43.], LIGHT);
            }
            for i in [0., 1., 2.] {
                let mut x = x - 101. + i * 101.;
                for y in [-30., -6.] {
                    self.build(&mut g.fire, [x, y + 5.1], [1.6, 0.8], [6.7, 7.7], LIGHT);
                    x += 18.;
                }
            }
        } else {
            // Cars wait beyond the arrival forecourt.
            for i in -15_i32..=15 {
                let x = x + i as f32 * 10.;
                if !self.owns(x, 82.) {
                    continue;
                }
                for offset in [0., 4.] {
                    self.build(land, [x + offset, 84.], [0.28, 8.], [0.85, 0.96], STONE);
                }
                if i % 3 != 0 && i.abs() >= 3 {
                    self.build(
                        land,
                        [x + 2., 84.],
                        [2.2, 5.],
                        [0.8, 1.95],
                        if i % 2 == 0 { OXIDE } else { STEEL },
                    );
                    self.build(land, [x + 2., 84.], [2., 3.], [1.95, 2.6], IRON);
                }
            }
            for i in -17_i32..=17 {
                let x = x + i as f32 * 10.;
                if !self.owns(x, -6.) {
                    continue;
                }
                self.build(land, [x, -11.5], [10., 0.5], [1.29, 1.41], GOLD);
                self.build(land, [x, -0.5], [10., 0.5], [1.29, 1.41], GOLD);
                if i % 3 == 0 {
                    self.build(land, [x + 3., -6.], [4., 1.], [1.3, 2.1], IRON);
                }
                if (i as f32 * 10.).abs() < half - 25. && i.abs() >= 3 {
                    for y in [6., 13.] {
                        self.build(&mut g.fire, [x, z + 14.6], [1.6, 0.5], [y, y + 2.], LIGHT);
                    }
                }
            }
        }
        self.train(land, -390., 4., 12, passenger);
        // Keep the rearmost wagon beyond the buffer stop on short sidings.
        self.train(land, (west + 52.).max(-766.), 28., 14, false);
        if passenger {
            self.train(land, 85., -16., 11, true);
        }
    }

    fn train(&self, land: &mut Batch, x: f32, z: f32, count: usize, passenger: bool) {
        let pitch = if passenger { 23. } else { 16. };
        // Wagons arrive in small consignments. Key their liveries to the
        // siding so neither the viewing tile nor a change of LOD shuffles them.
        let siding = (self.pos(x, z) * self.board.scale).round().as_ivec2();
        let lot = woods::pattern(siding) as usize;
        let paint = [
            0x80483b, 0x537078, 0x99513c, 0x966245, 0x516862, 0x635963, 0x834935,
        ];
        for i in 0..=count {
            let x = x + i as f32 * pitch;
            if !self.owns(x, z) {
                continue;
            }
            let length = pitch - 1.;
            if self.tile.is_none() {
                self.build(land, [x, z], [pitch, 2.6], [0.7, 1.9], IRON);
                let batch = woods::pattern(siding + IVec2::X * (i as i32 / 3));
                if i < count && !passenger && (lot + i).is_multiple_of(9) {
                    self.build(land, [x, z], [length, 3.1], [1.9, 2.12], 0x64534b);
                    continue;
                }
                let shade = if i == count {
                    GOLD
                } else if passenger {
                    0xc4b499
                } else {
                    let group = if i.is_multiple_of(3) {
                        batch >> 12
                    } else {
                        batch
                    };
                    paint[group as usize % paint.len()]
                };
                self.build(land, [x, z], [length, 3.1], [1.9, 4.8], shade);
                if i == count {
                    self.build(land, [x + length * 0.31, z], [4., 3.2], [4.7, 5.9], STEEL);
                } else if passenger {
                    self.build(land, [x, z], [pitch - 0.7, 3.3], [4.7, 5.1], 0xd6bd90);
                } else {
                    self.build(
                        land,
                        [x, z],
                        [pitch - 2., 2.5],
                        [4.6, 4.9],
                        tint(shade, 1.45),
                    );
                }
            } else if passenger || i == count {
                self.build(land, [x, z], [length - 1., 3.25], [3.2, 4.35], 0x263642);
                for dx in [-6., 0., 6.] {
                    self.build(land, [x + dx, z], [0.3, 3.35], [3., 4.6], STONE);
                }
            }
        }
    }

    fn freight(&self, g: &mut Geometry, kind: Settlement, east: f32) {
        let land = &mut g.land;
        let port = kind == Settlement::Port;
        let steel = kind == Settlement::Steelworks;
        let x = 380.;
        self.train(land, 430., -40., 23, false);
        self.train(land, 331., 28., 25, false);
        if self.tile.is_some() {
            for i in 0..15 {
                let x = 430. + i as f32 * 33.;
                if self.owns(x, -92.) {
                    self.build(land, [x, -52.], [12., 3.], [0., 3.], 0x8f6752);
                }
            }
            return;
        }
        for z in [78., -87.] {
            self.strip(land, [east * 0.26, z, east * 0.96, z], 30., 0.72, 0x696263);
        }
        let cranes = if port {
            5
        } else if steel {
            3
        } else {
            1
        };
        // Keep the outer crane on the apron at compact port terminals.
        let spacing = ((east - x - 20.) / (cranes - 1).max(1) as f32).min(137.);
        for i in 0..cranes {
            let x = x + i as f32 * spacing;
            let top = if port { 42. } else { 31. };
            let paint = if steel { OXIDE } else { GOLD };
            // Only the foundations follow the slope. Both running rails
            // share one elevation, including across a break in the grade.
            let u = self.board.scale.recip();
            let mut low = self.board.surface(self.pos(x, 46.));
            let mut high = low;
            for dx in [-17., 0., 17.] {
                for z in [14., 40., 67.] {
                    let y = self.board.surface(self.pos(x + dx, z));
                    low = low.min(y);
                    high = high.max(y);
                }
            }
            let at = |dx, y, z| point(self.pos(x + dx, z), high + y * u);
            let bottom = (low - high) / u - 1.;
            for z in [16., 65.] {
                land.block(
                    at(0., (bottom + 4.) * 0.5, z),
                    vec3(33., 4. - bottom, 4.) * u,
                    IRON,
                );
                for side in [-11., 11.] {
                    land.block(
                        at(side, (top + 4.) * 0.5, z),
                        vec3(4., top - 4., 4.) * u,
                        paint,
                    );
                }
            }
            for dx in [-11., 11.] {
                land.block(at(dx, top + 1.5, 46.), vec3(5., 5., 80.) * u, paint);
                land.block(at(dx, top + 4.2, 46.), vec3(1.6, 0.4, 80.) * u, STEEL);
            }
            for z in [10., 83.] {
                land.block(at(0., top + 1.5, z), vec3(23., 3., 3.) * u, paint);
                for dx in [-11., 11.] {
                    g.fire
                        .block(at(dx, top + 4.9, z), vec3(1.6, 1.5, 1.6) * u, LIGHT);
                }
            }
            // Exchange beds between the legs and the two sidings, clear of
            // the turnout and the wagons waiting on the first track.
            let landings = [22., 59.].map(|z| {
                land.block(
                    at(0., (bottom + 2.) * 0.5, z),
                    vec3(14., 2. - bottom, 5.) * u,
                    IRON,
                );
                land.block(at(0., 2.3, z), vec3(13., 0.6, 4.8) * u, STEEL);
                at(0., 2.6, z)
            });
            g.cranes.push(cranes::Crane {
                landings,
                rail: high + (top + 4.4) * u,
                transit: high + top * 0.54 * u,
                cargo: vec3(12., 4., 4.) * u,
                trolley: vec3(36., 5.8, 9.) * u,
            });
        }
        for (i, x) in station::loading_bays(east) {
            if steel && i % 2 == 0 {
                for j in -2..=2 {
                    let p = self.pos(x + j as f32 * 20., -87.);
                    if self.board.draw_ruin(land, p) {
                        continue;
                    }
                    let u = self.board.scale.recip();
                    let base = point(p, self.board.surface(p));
                    land.taper(
                        base - Vec3::Y * 8. * u,
                        8. * u,
                        8. * u,
                        39. * u,
                        8,
                        0x866e63,
                    );
                    land.taper(base + Vec3::Y * 31. * u, 8. * u, 2. * u, 5. * u, 8, IRON);
                }
            } else {
                self.build(land, [x, -87.], [104., 24.], [0., 15.], 0x866e63);
                self.build(land, [x, -87.], [106., 26.], [15., 17.], 0x475461);
                for dx in [-37., -12., 13., 38.] {
                    self.build(land, [x + dx, -87.], [8., 22.], [17., 18.], MORTAR);
                }
            }
            let rows = if port { 3 } else { 1 };
            for r in 0..rows {
                for j in 0..7 {
                    let seed = woods::pattern(ivec2((i * 7 + j) as i32, r)) as usize;
                    if seed.is_multiple_of(8) {
                        continue;
                    }
                    let shade = [OXIDE, 0x537078, 0xc18b58, 0x73615c][seed % 4];
                    self.build(
                        land,
                        [x + j as f32 * 14. - 42., 73. + r as f32 * 5.],
                        [12., 3.],
                        [0.3, 3.4 + 2.6 * (seed % 3) as f32],
                        shade,
                    );
                }
            }
        }
    }
}

#[test]
fn freight_sidings_mix_laden_wagons_with_empty_flats() {
    let board = Board::new(3);
    let site = Yard {
        board: &board,
        crossing: Vec2::ZERO,
        tile: None,
    };
    let mut cars = Batch::default();
    site.train(&mut cars, 430., -40., 23, false);
    let mut heights = [0f32; 23];
    for vertex in &cars.points {
        let p = Vec3::from(*vertex);
        let i = ((p.x * board.scale - 430.) / 16.).round() as usize;
        if i < heights.len() {
            heights[i] = heights[i].max((p.y - board.surface(p.xz())) * board.scale);
        }
    }
    let flats = heights.iter().filter(|&&h| h < 2.5).count();
    assert!((1..=6).contains(&flats), "{heights:?}");
}

#[test]
fn every_city_terminal_fits_its_strip_and_leaves_a_level_crossing() {
    for map in 0..maps::COUNT {
        let b = Board::new(map);
        let mut budget = 0;
        for (id, site) in b.map.buildings.iter().enumerate() {
            let [width, depth] = site.size;
            let mut yard = Geometry::default();
            b.railyard(&mut yard, id, false, None);
            if !b.map.buildings[id].settlement.is_city() {
                assert!(yard.land.points.is_empty() && yard.fire.points.is_empty());
                continue;
            }
            assert!(!yard.land.points.is_empty() && !yard.fire.points.is_empty());
            assert!(!yard.cranes.is_empty());
            budget = budget.max((yard.land.points.len() + yard.fire.points.len()) / 3);
            let live = yard.land.points.len();
            for tri in yard.land.points.as_chunks::<3>().0 {
                let vertices = tri.map(Vec3::from);
                let lifts = vertices.map(|v| (v.y - b.surface(v.xz())) * b.scale);
                if lifts.iter().all(|&h| (h - 0.72).abs() < 0.01) {
                    let mid = (vertices[0] + vertices[1] + vertices[2]) / 3.;
                    let lift = (mid.y - b.surface(mid.xz())) * b.scale;
                    assert!(
                        (lift - 0.72).abs() < 0.05,
                        "{} cargo terrace is {lift} m from ground",
                        b.map.name
                    );
                }
            }
            let mut rubble = Geometry::default();
            b.railyard(&mut rubble, id, true, None);
            assert!(rubble.cranes.is_empty());
            assert!(rubble.fire.points.is_empty() && rubble.land.points.len() < live);

            let layout = b.layout(id);
            let crossing_x = (site.pos[0] - width / 14.) / b.scale;
            for entry in &layout.avenue[6..] {
                assert!((entry.x - crossing_x).abs() * b.scale < 0.01);
            }
            for block in &layout.blocks {
                assert!(
                    block
                        .edge
                        .iter()
                        .all(|q| q.y * b.scale - site.pos[1] <= depth * 2.5 / 7. + 0.01)
                );
            }
            let lo = Vec2::from(site.pos) - Vec2::from(site.size) * 0.5;
            let hi = lo + Vec2::from(site.size);
            let [min, max] = [lo, hi].map(|p| (p / (b.scale * 2.)).floor().as_ivec2());
            for x in min.x..=max.x {
                for z in min.y..=max.y {
                    b.railyard(&mut yard, id, false, Some(ivec2(x, z)));
                }
            }
            assert!(yard.land.points.len() > live);
            let mut span = [0_f32; 2];
            for &v in yard.land.points.iter().chain(&yard.fire.points) {
                let p = Vec3::from(v);
                let offset = p.xz() * b.scale - Vec2::from(site.pos);
                assert!(
                    offset.x.abs() <= width / 2.,
                    "{} yard {offset:?} width {width}",
                    site.name
                );
                assert!(
                    (depth * 2.5 / 7. ..=depth / 2.).contains(&offset.y),
                    "{} yard {offset:?} depth {depth}",
                    site.name
                );
                let h = (p.y - b.surface(p.xz())) * b.scale;
                if h > 1. {
                    assert!(
                        (offset.x + width / 14.).abs() > 10.,
                        "obstructed crossing at {offset:?}"
                    );
                }
                span[0] = span[0].min(offset.x);
                span[1] = span[1].max(offset.x);
            }
            assert!(span[1] - span[0] > width * 0.90);
        }
        println!("{} • up to {budget} railway triangles", b.map.name);
        assert!((1..15_000).contains(&budget));
    }
}

#[test]
fn station_halls_and_depots_are_solid_but_the_crossing_stays_open() {
    for index in 0..maps::COUNT {
        let b = Board::new(index);
        for site in b.map.buildings.iter().filter(|v| v.settlement.is_city()) {
            let [w, d] = site.size;
            let centre = Vec2::from(site.pos) + vec2(-w / 14., d * 3. / 7.);
            let at = |x, z| (centre + vec2(x, z)).to_array();
            assert!(b.map.walkable(at(0., 0.)));
            assert!(
                !b.map.walkable(at(-235., -50.)),
                "{} station is walkable",
                site.name
            );
            assert!(
                !b.map.walkable(at(350., -87.)),
                "{} freight yard is walkable",
                site.name
            );
        }
    }
}
