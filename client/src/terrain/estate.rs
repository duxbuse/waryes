//! Field ownership, crops and street verges. Farm buildings and plantings
//! come from the same survey used for movement and sight.
use super::*;
use maps::districts::{Farmyard, Field, fit_parcel};
use std::ops::Range;

const VERGE_LIFT: f32 = 0.09;

#[derive(Default)]
struct Farms {
    plots: Vec<Field>,
    yards: Vec<Vec<Farmyard>>,
    reservations: Vec<Rect>,
    // Each household owns a range of fields in the same sector.
    // The outer index is the atlas site, the inner index is the house.
    holdings: Vec<Vec<Range<usize>>>,
}

/// Village homes, outlying farmhouses and total fields.
pub(crate) fn farm_counts(map: usize, id: usize) -> (usize, usize, usize) {
    let farms = Board::new(map).farms();
    let houses = &farms.holdings[id];
    let yards = farms.yards[id].len();
    (
        houses.len() - yards,
        yards,
        houses.iter().map(Range::len).sum(),
    )
}

fn yard_bounds(yard: &Farmyard) -> Rect {
    Rect::from_center_size(yard.centre, vec2(117., 90.) * yard.scale)
}

/// Return the parent village, dwellings and fields for the farm under the pointer.
pub(crate) fn farm_at(map: usize, point: Vec2) -> Option<(usize, usize, usize)> {
    let board = Board::new(map);
    let point = point * (board.map.size / maps::get(map).size);
    let farms = board.farms();
    for (id, yards) in farms.yards.iter().enumerate() {
        if let Some(index) = yards
            .iter()
            .position(|yard| yard_bounds(yard).contains(point))
        {
            // farm_homes appends one dwelling per yard after the village houses.
            let houses = &farms.holdings[id];
            let dwellings = yards[index]
                .buildings()
                .iter()
                .filter(|plot| plot.kind == b'c')
                .count();
            return Some((
                id,
                dwellings,
                houses[houses.len() - yards.len() + index].len(),
            ));
        }
    }
    None
}

impl Board {
    pub(super) fn yard_at_gate(&self, geo: &mut Geometry, origin: Vec2, side: f32) {
        let u = self.scale.recip();
        let at = |x: f32, z: f32| origin + vec2(x * side, z) * u;
        let gate = woods::pattern((origin * 10.).round().as_ivec2() + ivec2(self.id as i32, 47));
        // Cold storage, goods depots and farm sheds borrow their finish
        // from the adjacent district. Retain a few older roofs per yard.
        let row = if origin.y < -10. {
            0
        } else if origin.y > 10. {
            2
        } else {
            1
        };
        let rack = match self.id {
            0 => [0x75826b, 0x606c7a, 0x9e593e],
            1 => [0x8d4632, 0x436668, 0x69555b],
            2 => [0x874327, 0x464656, 0x8e805f],
            3 => [0x8596a5, 0x435361, 0x784236],
            _ => [0x956447, 0x485873, 0x697259],
        }[row];
        let concrete = mix(0x807b71, self.paint.floor[1], 0.32);
        let asphalt = mix(0x494951, self.paint.floor[0], 0.28);
        for dir in [-1., 1.] {
            let wing = woods::pattern(ivec2(gate as i32, dir as i32));
            let slab = |mesh: &mut Batch, [x, y, w, d]: [f32; 4], lift, paint| {
                self.drape(
                    mesh,
                    [
                        at(x, y * dir),
                        at(x, (y + d) * dir),
                        at(x + w, (y + d) * dir),
                        at(x + w, y * dir),
                    ],
                    lift,
                    paint,
                );
            };
            let apron = mix(asphalt, concrete, 0.19 + 0.32 * woods::byte(wing, 0));
            // Two through lanes connect the loading platforms. Keep the
            // shoulders broken up with soil showing between the end bays.
            for x in [170., 590.] {
                slab(&mut geo.land, [x - 16., 12., 32., 491.], 0.14, apron);
                for offset in [-8., 3.] {
                    slab(&mut geo.land, [x + offset, 16., 5., 482.], 0.23, asphalt);
                }
            }
            // One open staging strip per wing, striped parking pockets
            // or a pair of worn machinery tracks on the inside approach.
            let x = if woods::byte(wing, 1) > 0.5 {
                210.
            } else {
                354.
            };
            slab(&mut geo.land, [x, 42., 330., 61.], 0.16, apron);
            if row == 1 || (row == 0 && side > 0.) {
                for i in 0..=8 {
                    slab(
                        &mut geo.land,
                        [x + 29. + i as f32 * 34., 48., 2.5, 45.],
                        0.23,
                        0xaf9763,
                    );
                }
            } else {
                for offset in [0., 11.] {
                    slab(
                        &mut geo.land,
                        [x + 13., 64. + offset, 289., 5.],
                        0.23,
                        tint(asphalt, 0.82),
                    );
                }
            }
            for row in 0..3 {
                let z = row as f32 * 124. + 159.;
                slab(&mut geo.land, [43., z + 32., 701., 50.], 0.16, apron);
                let bays = self.map.gate_sheds(self.pos(origin), dir, row);
                for (col, &(x, w)) in bays.iter().enumerate() {
                    let key = woods::pattern(ivec2(wing as i32, row * 6 + col as i32));
                    let pad = mix(apron, concrete, 0.31 + 0.49 * woods::byte(key, 1));
                    let width = w + 16. + 9. * woods::byte(key, 0);
                    slab(
                        &mut geo.land,
                        [x - width * 0.5, z - 38., width, 90.],
                        0.18,
                        pad,
                    );
                    let p = at(x, z * dir);
                    if self.draw_ruin(&mut geo.land, p) {
                        continue;
                    }
                    let start = geo.land.points.len();
                    let base = point(p, self.surface(p));
                    let roof = Vec3::Y * (18. * u);
                    let finish = [0x875742, 0x515d64, 0x938d7f, 0x616754][(key as usize >> 6) % 4];
                    let local = mix(rack, self.paint.roof, if side > 0. { 0.23 } else { 0.06 });
                    let metal = mix(local, finish, 0.14 + 0.45 * woods::byte(key, 3));
                    geo.land
                        .block(base, vec3(w, 35., 54.) * u, mix(asphalt, pad, 0.4));
                    geo.land.block(
                        base + roof,
                        vec3(w + 2., 1.7, 56.) * u,
                        tint(metal, 0.86 + 0.31 * woods::byte(key, 2)),
                    );
                    // Vary the ridge vents and roof lights on the existing
                    // sheds. Their footprints still match the simulation.
                    if w > 87. {
                        // Repeating roof monitors on the high-bay stores.
                        let n = (w / 19.).floor() as i32;
                        for i in 0..n {
                            let x = (i as f32 - (n - 1) as f32 * 0.5) * 18.;
                            let ridge = base + vec3(x, 19.3, 0.) * u;
                            geo.land
                                .block(ridge, vec3(12., 2.2, 42.) * u, tint(metal, 1.2));
                            geo.land.block(
                                ridge + vec3(-4., 1.3, 0.) * u,
                                vec3(3., 1.2, 36.) * u,
                                mix(metal, 0x89acac, 0.62),
                            );
                        }
                    }
                    let lights = if w > 87. { 0 } else { key % 4 };
                    let fixtures: &[f32] = match lights {
                        0 => &[],
                        1 => &[0.],
                        2 => &[-13., 13.],
                        _ => &[-14., 0., 14.],
                    };
                    for &dz in fixtures {
                        geo.land.block(
                            base + vec3(0., 19.3, dz) * u,
                            vec3(w * 0.66, 1.8, 4.) * u,
                            mix(metal, 0xabc2bf, 0.51),
                        );
                    }
                    geo.land.architecture(start, self.id);
                    for i in [-1., 1.] {
                        slab(
                            &mut geo.land,
                            [x + i * w * 0.45, z + 30., 1.6, 18.],
                            0.26,
                            mix(pad, 0xd9b979, 0.68),
                        );
                        let p = at(x + w * i * 0.58, (z + 28.) * dir);
                        let post = point(p, self.surface(p));
                        geo.land
                            .taper(post, 0.64 * u, 0.28 * u, 16. * u, 4, 0x393840);
                        geo.fire
                            .block(post + Vec3::Y * 16. * u, vec3(2.4, 1.6, 2.4) * u, 0xffb36d);
                    }
                    let count = (key >> 15) % 5;
                    for i in 0..count {
                        let p = at(x + 16. * (i as f32 - 1.5), (z + 40.) * dir);
                        let c = [0x884b32, 0x66716e, 0x524b41, 0x393942]
                            [((key >> 21) + i / 2) as usize % 4];
                        geo.land
                            .block(point(p, self.surface(p) + u), vec3(12., 6., 5.) * u, c);
                    }
                }
            }
        }
    }

    pub(super) fn terraces(&self, geo: &mut Geometry) {
        // Keep allotments clear of working farms and access tracks.
        // These bounds and the street tests use map metres.
        for id in 0..self.map.buildings.len() {
            self.outskirts(&mut geo.land, id);
        }
        for plot in self.fields() {
            let ordinal = plot.index;
            let ground = match self.id {
                1 => [0x806052, 0x9d7f59, 0x747344, 0x60503f],
                2 => [0x975742, 0xb17d43, 0x9a6c4b, 0x826a51],
                3 => [0x768085, 0x637681, 0x8b8c91, 0x74838b],
                _ => [0x82753f, 0xbc974d, 0x9e8d53, 0x755944],
            };
            let paint = match plot.crop {
                Settlement::Grain => ground[ordinal % 4],
                Settlement::Orchard => [0x637a48, 0x827043, 0x506539][ordinal % 3],
                _ if self.id == 3 => ground[ordinal % 4],
                _ => [0x658045, 0x706b3f, 0x7d884c, 0x526438][ordinal % 4],
            };
            let family = match plot.crop {
                Settlement::Grain => ground[1],
                _ if self.id == 3 => ground[3],
                _ => 0x667744,
            };
            let paint = tint(mix(paint, family, 0.33), plot.shade);
            let land = &mut geo.land;
            self.crop(land, plot.bounds, 0.10, paint);
            if let Some([a, b]) = plot.track {
                let side = (b - a).normalize().perp() * (2.9 / self.scale);
                self.drape(
                    land,
                    [a - side, a + side, b + side, b - side],
                    0.19,
                    0x86755d,
                );
            }
            let mut row = |along: f32, w: f32, h, colour| {
                let half = w / (plot.width * 2.);
                self.crop(land, plot.strip(along - half, along + half), h, colour);
            };
            let verge = verge_width(plot);
            let grass = mix(paint, self.paint.pine[0], 0.34);
            row(verge * 0.5, plot.width * verge, 0.14, grass);
            if plot.crop != Settlement::Dairy {
                for k in 1..plot.rows {
                    let u = k as f32 / plot.rows as f32;
                    let (width, ink) = if plot.crop == Settlement::Orchard {
                        (7.5, 0x32492f)
                    } else {
                        (4.2, tint(paint, 0.81))
                    };
                    row(u, width, 0.17, ink);
                }
            } else {
                // A continuous grass margin remains when distant posts retire.
                let fraction =
                    (3.5 / (plot.bounds[0].distance(plot.bounds[1]) * self.scale)).min(0.07);
                for (a, b) in [(0., fraction), (1. - fraction, 1.)] {
                    self.crop(
                        land,
                        [
                            plot.at(verge, a),
                            plot.at(verge, b),
                            plot.at(1., b),
                            plot.at(1., a),
                        ],
                        0.15,
                        grass,
                    );
                }
            }
            plot.windbreaks(self.scale, |p, height, shade| {
                self.windbreak(land, p, height / self.scale, shade);
            });
        }
    }

    fn outskirts(&self, land: &mut Batch, id: usize) {
        let site = &self.map.buildings[id];
        let layout = self.layout(id);
        let avenue = layout.avenue.map(|p| p * self.scale);
        let cross = layout.cross.map(|p| p * self.scale);
        let mut streets: Vec<Rect> = layout
            .blocks
            .iter()
            .chain(&layout.suburbs)
            .map(|block| envelope(block.edge.map(|p| p * self.scale)))
            .collect();
        if site.settlement.is_city() {
            let [w, d] = site.size;
            streets.push(Rect::from_center_size(
                Vec2::from(site.pos) + vec2(0., 3. * d / 7.),
                vec2(w, d / 7.),
            ));
        }
        let Some(core) = streets.iter().copied().reduce(|a, b| a.union(b)) else {
            return;
        };
        let vicinity = core.inflate(300.);
        let fields: Vec<_> = self
            .farm_reservations()
            .iter()
            .filter(|f| f.intersect(vicinity).area() > 0.)
            .collect();
        let mut verges = Vec::new();
        let clear = |points: [Vec2; 4], placed: &[Rect]| {
            let area = envelope(points);
            if streets
                .iter()
                .chain(placed)
                .any(|r| r.intersect(area).area() > 0.)
                || fields.iter().any(|f| f.intersect(area).area() > 0.)
                || self
                    .map
                    .districts(self.id)
                    .road_crosses(area.min, area.max, &avenue, cross)
            {
                return false;
            }
            if self.map.buildings.iter().enumerate().any(|(n, b)| {
                n != id
                    && Rect::from_center_size(b.pos.into(), b.size.into())
                        .inflate(330.)
                        .intersect(area)
                        .area()
                        > 0.
            }) {
                return false;
            }
            points.into_iter().chain([area.center()]).all(|p| {
                p.abs().max_element() < self.map.size * 0.499
                    && self.map.shore(p.into()) > 90.
                    && self.map.park_at(p.into()).is_none()
                    && (!site.settlement.is_farm()
                        || self.map.cover(p.into()) < maps::WOODLAND_THRESHOLD)
            })
        };
        // Follow the actual street ends, including recesses between
        // suburbs. Inward-facing sides belong to the adjoining block.
        for (index, block) in streets.iter().enumerate() {
            let core = block.inflate(12.);
            let [a, b] = [core.min, core.max];
            for (side, [start, end]) in [
                [a, vec2(a.x, b.y)],
                [vec2(a.x, b.y), b],
                [b, vec2(b.x, a.y)],
                [vec2(b.x, a.y), a],
            ]
            .into_iter()
            .enumerate()
            {
                let out = (end - start).normalize().perp();
                if out.dot(start - Vec2::from(site.pos)) < 0. {
                    continue;
                }
                let farm = site.settlement.is_farm();
                let width = if farm { 120. } else { 315. };
                let count = (start.distance(end) / width).ceil() as usize;
                for i in 0..count {
                    let seed = id * 7 + side * 13 + i * 17 + index * 11;
                    if seed.is_multiple_of(6) {
                        continue;
                    }
                    // Narrow at the town perimeter, varied at the outer edge.
                    let at = |k: f32, depth: f32| {
                        let depth = if farm { depth * 0.45 } else { depth };
                        start.lerp(end, (i as f32 + k) / count as f32) + out * depth
                    };
                    let bounds = [
                        at(0.023, 0.),
                        at(
                            0.06 + 0.04 * (seed % 3) as f32,
                            95. + 37. * (seed % 5) as f32,
                        ),
                        at(
                            0.97 - 0.08 * (seed % 2) as f32,
                            99. + 34. * (seed % 6) as f32,
                        ),
                        at(0.97, 0.),
                    ];
                    if let Some(points) = fit_parcel(bounds, |p| clear(p, &verges)) {
                        verges.push(envelope(points));
                        self.verge(land, site.settlement, points.map(|q| q / self.scale), seed);
                    }
                }
            }
        }
    }

    fn verge(&self, land: &mut Batch, kind: Settlement, [a, b, c, d]: [Vec2; 4], seed: usize) {
        use Settlement::*;
        let u = self.scale.recip();
        let at = |x: f32, z: f32| a.lerp(b, z).lerp(d.lerp(c, z), x);
        let patch = |land: &mut Batch, l, r, near, far, h, color| {
            self.drape(
                land,
                [at(l, near), at(l, far), at(r, far), at(r, near)],
                h,
                color,
            )
        };
        let spoil = matches!(kind, Steelworks | Works) && !seed.is_multiple_of(3);
        let freight = matches!(kind, Depot | Port) && !seed.is_multiple_of(3);
        let planted = matches!(kind, Market | Mill | Exchange | Abbey) && seed.is_multiple_of(2);
        let ground = if spoil {
            0x624c42
        } else if freight {
            0x524f4f
        } else if self.id == 3 {
            0x7b8c99
        } else {
            mix(0x657349, self.paint.floor[seed % 3], 0.46)
        };
        let start = land.points.len();
        patch(
            land,
            0.,
            1.,
            0.,
            1.,
            VERGE_LIFT,
            tint(ground, 0.87 + 0.1 * (seed % 4) as f32),
        );
        if !spoil && !freight {
            land.pasture(start);
        }
        if spoil || freight {
            patch(
                land,
                0.07,
                0.93,
                0.09,
                0.71,
                0.14,
                if spoil { 0x775948 } else { 0x666064 },
            );
            if spoil {
                let count = 2 + seed % 4;
                for n in 0..count {
                    let k = woods::pattern(ivec2(seed as i32, n as i32));
                    let p = at(
                        0.17 + n as f32 * 0.66 / (count - 1) as f32,
                        0.26 + 0.25 * woods::byte(k, 1),
                    );
                    let h = (8. + 9. * woods::byte(k, 0)) * u;
                    land.taper(
                        point(p, self.surface(p) - h * 0.6),
                        h * (1.12 + 0.48 * woods::byte(k, 2)),
                        h * 0.31,
                        h * 1.29,
                        7,
                        [0x483d39, 0x604639, 0x39363a][k as usize % 3],
                    );
                }
            } else {
                for n in 0..(5 + seed % 6) {
                    let p = at(0.18 + (n % 5) as f32 * 0.155, 0.25 + 0.22 * (n / 5) as f32);
                    let size = if (d - a).x.abs() > (d - a).y.abs() {
                        vec3(12., 5., 4.)
                    } else {
                        vec3(4., 5., 12.)
                    };
                    land.block(
                        point(p, self.surface(p) + 1.5 * u),
                        size * u,
                        [0x713f32, 0x63564c, 0x394958][(seed + n) % 3],
                    );
                }
            }
        } else if planted {
            // Small vegetable allotments divided by a common footpath.
            for n in 0..6 {
                let left = 0.07 + n as f32 * 0.145;
                for (near, far) in [(0.08, 0.39), (0.44, 0.78)] {
                    patch(
                        land,
                        left,
                        left + 0.123,
                        near,
                        far,
                        0.15,
                        [0x696040, 0x47553a, 0x62523f][(n + seed) % 3],
                    );
                }
            }
        } else {
            // A pasture and a smaller paddock share a tree-lined access lane.
            // Vary the split and the end left uncut on successive parcels.
            let split = 0.28 + 0.09 * (seed % 6) as f32;
            let (left, right) = if seed.is_multiple_of(2) {
                (0.04, split - 0.03)
            } else {
                (split + 0.03, 0.96)
            };
            let hay = if self.id == 3 { 0x9eacb1 } else { 0x9f8658 };
            let start = land.points.len();
            patch(land, left, right, 0.06, 0.84, 0.14, mix(ground, hay, 0.68));
            land.pasture(start);
            patch(land, split - 0.014, split + 0.014, 0., 0.88, 0.16, 0x948567);
            patch(land, 0.03, 0.97, 0.87, 0.93, 0.18, self.paint.pine[0]);
            // The farm survey already supplies its windbreaks. Keep the
            // remaining space between buildings and crops low and open.
            if kind.is_farm() {
                return;
            }
            for k in 0..6 {
                let p = at(split - 0.054, 0.12 + 0.13 * k as f32);
                let height = (10. + ((k + seed) % 7) as f32) * u;
                self.windbreak(land, p, height, k % 2);
            }
        }
        // Screen service yards and tie both paddocks together. Stagger
        // heights and intervals so neighbouring boundaries don't repeat.
        for k in 0..10 {
            let noise = woods::pattern(ivec2(seed as i32, k));
            let p = at(
                (k as f32 + 0.35 + woods::byte(noise, 0) * 0.3) / 10.,
                0.87 + 0.06 * woods::byte(noise, 1),
            );
            let h = (11. + 8. * woods::byte(noise, 2)) * u;
            self.windbreak(land, p, h, noise as usize % 2);
        }
    }

    pub(super) fn farm_detail(&self, geo: &mut Geometry, tile: IVec2) {
        let u = self.scale.recip();
        for plot in self.fields() {
            // Each parcel belongs to exactly one streamed tile. The tile
            // margin exceeds the longest half-parcel on these maps.
            if (plot.at(0.5, 0.5) * 0.5).floor().as_ivec2() != tile {
                continue;
            }
            let offset = verge_width(plot) * 0.5;
            let ends = [plot.at(offset, 0.), plot.at(offset, 1.)];
            let style = match plot.crop {
                Settlement::Orchard => Fence::Braced,
                Settlement::Dairy => Fence::Paddock,
                _ => Fence::SplitRail,
            };
            let gate = plot.track.map(|[p, _]| p);
            self.fence(&mut geo.land, ends, style, plot.index as u32, gate);
            match plot.crop {
                Settlement::Orchard => {
                    plot.orchard(self.scale, |p, radius, size| {
                        let shade = [0x475735, 0x5c663d, 0x455039, 0x665f31][size];
                        self.plant_tree(
                            &mut geo.land,
                            p,
                            (2. + 1.2 * radius) * u,
                            radius * u,
                            shade,
                            Species::Apple,
                        );
                    });
                }
                Settlement::Dairy => {
                    for [a, b] in [[ends[0], plot.bounds[3]], [ends[1], plot.bounds[2]]] {
                        // The long side already has a corner post.
                        let start = a + (b - a).normalize() * (0.6 * u);
                        self.fence(&mut geo.land, [start, b], style, plot.index as u32, gate);
                    }
                }
                _ => {
                    for i in 0..(3 + plot.index % 4) {
                        let p = plot.at(
                            0.15 + 0.13 * i as f32,
                            0.12 + 0.17 * ((i * 3 + plot.index) % 5) as f32,
                        );
                        geo.land.block(
                            point(p, self.surface(p) + u * 0.74),
                            vec3(3.4, 1.7, 2.5) * u,
                            0xbc9452,
                        );
                    }
                }
            }
        }
    }

    fn fields(&self) -> &'static [Field] {
        &self.farms().plots
    }

    /// Surveyed plots, yards and access tracks in map metres.
    pub(super) fn farm_reservations(&self) -> &'static [Rect] {
        &self.farms().reservations
    }

    pub(super) fn farmyards(&self, id: usize) -> &'static [Farmyard] {
        &self.farms().yards[id]
    }

    fn farms(&self) -> &'static Farms {
        use std::sync::OnceLock;
        static FARMS: [OnceLock<Farms>; maps::COUNT] = [const { OnceLock::new() }; maps::COUNT];
        FARMS[self.id].get_or_init(|| {
            let mut farms = Farms::default();
            for (id, site) in self.map.buildings.iter().enumerate() {
                let mut holdings = Vec::new();
                let mut yards = Vec::new();
                if site.settlement.is_farm() {
                    let first = farms.plots.len();
                    let land = self.map.districts(self.id).farmland(id);
                    yards = land.yards;
                    let homes = land.homes;
                    farms.plots.extend(land.plots);
                    let centre = Vec2::from(site.pos) / self.scale;
                    holdings = apportion(&mut farms.plots[first..], first, centre, &homes);
                }
                farms.holdings.push(holdings);
                farms.yards.push(yards);
            }
            for field in &farms.plots {
                farms
                    .reservations
                    .push(envelope(field.bounds.map(|p| p * self.scale)));
                if let Some([a, b]) = field.track {
                    farms
                        .reservations
                        .push(Rect::from_corners(a * self.scale, b * self.scale).inflate(6.));
                }
            }
            for yard in farms.yards.iter().flatten() {
                farms.reservations.push(yard_bounds(yard));
                farms
                    .reservations
                    .push(Rect::from_corners(yard.centre, yard.gate).inflate(8.));
                farms
                    .reservations
                    .push(Rect::from_corners(yard.gate, yard.verge).inflate(8.));
            }
            farms
        })
    }
}

fn verge_width(plot: &Field) -> f32 {
    0.072_f32.min(8. / plot.width)
}

pub(super) fn envelope(bounds: [Vec2; 4]) -> Rect {
    let lo = bounds.into_iter().fold(bounds[0], Vec2::min);
    let hi = bounds.into_iter().fold(bounds[0], Vec2::max);
    Rect::from_corners(lo, hi)
}

// Sweep the homes and fields in the same direction, so each household
// works one sector. Divide surplus land after each home has its five
// fields. A large farmstead gets a larger share, up to fifty fields.
fn apportion(plots: &mut [Field], first: usize, centre: Vec2, homes: &[Vec2]) -> Vec<Range<usize>> {
    // Give the commercial holding a larger share of the surplus so
    // compact districts still support both small and large farms.
    const SHARES: [usize; 13] = [1, 0, 2, 1, 1, 8, 1, 0, 2, 1, 1, 2, 1];
    let direction = |p: Vec2| (p - centre).to_angle();
    plots.sort_by(|a, b| direction(a.at(0.5, 0.5)).total_cmp(&direction(b.at(0.5, 0.5))));
    let mut order: Vec<_> = (0..homes.len()).collect();
    order.sort_by(|&a, &b| direction(homes[a]).total_cmp(&direction(homes[b])));
    let share = |id: usize| SHARES[id % SHARES.len()];
    let mut weight: usize = order.iter().copied().map(share).sum();
    // These are fixed atlas sites. Flag a bad layout at source instead of
    // silently assigning fields twice or leaving an empty homestead.
    assert!(
        (5 * homes.len()..=50 * homes.len()).contains(&plots.len()),
        "invalid field count {} for {} homes at {centre}",
        plots.len(),
        homes.len()
    );
    let mut surplus = plots.len() - 5 * homes.len();
    let mut result = vec![0..0; homes.len()];
    let mut start = 0;
    for (i, id) in order.into_iter().enumerate() {
        let remaining = homes.len() - i - 1;
        let reserve = surplus.saturating_sub(45 * remaining);
        let extra = (surplus * share(id) / weight.max(1)).clamp(reserve, 45);
        let end = start + 5 + extra;
        result[id] = first + start..first + end;
        for plot in &mut plots[start..end] {
            plot.shade = [0.88, 1., 1.10, 0.94, 1.06][id % 5];
        }
        start = end;
        weight -= share(id);
        surplus -= extra;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_fence_has_narrow_posts_and_open_rails() {
        let mut board = Board::new(0);
        board.close_detail = true;
        let mut land = Batch::default();
        let line = [Vec2::ZERO, vec2(0., 100.) / board.scale];
        board.fence(&mut land, line, Fence::Braced, 123, None);
        let mut rails = 0;
        let mut posts = 0;
        for tri in land.points.as_chunks::<3>().0 {
            let pts = tri.map(|v| Vec3::from(v) * board.scale);
            let min = pts.into_iter().reduce(Vec3::min).unwrap();
            let max = pts.into_iter().reduce(Vec3::max).unwrap();
            let span = max - min;
            assert!(span.x < 0.7, "solid wall spans {} m", span.x);
            if span.z > 3. && span.y < 0.4 {
                rails += 1;
            }
            if span.z < 0.7 && span.y > 1.5 {
                posts += 1;
            }
        }
        assert!(
            rails > 20 && posts > 20,
            "{rails} rail and {posts} post triangles"
        );
    }

    #[test]
    fn units_can_cross_a_rendered_orchard_rail_away_from_the_gate() {
        let mut board = Board::new(0);
        board.close_detail = true;
        let field = board
            .fields()
            .iter()
            .find(|f| f.crop == Settlement::Orchard && f.track.is_none())
            .unwrap();
        let mut geo = Geometry::default();
        let tile = (field.at(0.5, 0.5) * 0.5).floor().as_ivec2();
        board.farm_detail(&mut geo, tile);
        let mid = field.at(verge_width(field) * 0.5, 0.5);
        // Locate a long edge of an actual upper rail, clear of the
        // windbreak trunks that still block movement.
        let [a, b] = geo
            .land
            .points
            .as_chunks::<3>()
            .0
            .iter()
            .find_map(|tri| {
                let [a, b, _] = tri.map(Vec3::from);
                let h = (a.y - board.surface(a.xz())) * board.scale;
                (a.xz().distance(b.xz()) * board.scale > 4.
                    && (h - 1.72).abs() < 0.18
                    && a.midpoint(b).xz().distance(mid) * board.scale < 3.)
                    .then_some([a.xz(), b.xz()])
            })
            .expect("rail across the middle of the orchard edge");
        let across = (b - a).normalize().perp() * (7. / board.scale);
        let [from, to] = [-across, across].map(|offset| board.pos(a.midpoint(b) + offset));
        assert!(board.map.segment_open(from, to));
        assert_eq!(board.map.route(from, to, false), vec![to]);
    }

    #[test]
    fn fences_have_upward_caps_and_leave_the_gate_clear_in_either_direction() {
        let board = Board::new(0);
        let mut strip = [vec2(4., 0.), vec2(4., 200.)].map(|p| p / board.scale);
        let gate = vec2(4., 100.) / board.scale;
        for _ in 0..2 {
            let mut land = Batch::default();
            board.fence(&mut land, strip, Fence::Paddock, 123, Some(gate));
            assert!(!land.points.is_empty());
            for tri in land.points.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(Vec3::from);
                assert!((b - a).cross(c - a).y > 0.);
                assert!(
                    [a, b, c]
                        .iter()
                        .all(|p| (p.z - gate.y).abs() * board.scale > 4.)
                );
            }
            strip.reverse();
        }
    }

    #[test]
    fn field_margins_have_fence_posts_between_surveyed_trees() {
        let board = Board::new(0);
        let field = board
            .fields()
            .iter()
            .find(|f| {
                f.crop == Settlement::Grain
                    && f.bounds[0].distance(f.bounds[1]) * board.scale > 300.
            })
            .unwrap();
        let tile = (field.at(0.5, 0.5) * 0.5).floor().as_ivec2();
        let mut geo = Geometry::default();
        board.farm_detail(&mut geo, tile);
        let [a, b, _, _] = field.bounds;
        let border = (b - a).normalize();
        let raised = geo
            .land
            .points
            .iter()
            .filter(|&&[x, y, z]| {
                let p = vec2(x, z);
                (p - a).perp_dot(border).abs() * board.scale <= 7.
                    && (0.0..a.distance(b)).contains(&(p - a).dot(border))
                    && (2.0..2.5).contains(&((y - board.surface(p)) * board.scale))
            })
            .count();
        assert!(raised >= 24);
    }

    #[test]
    fn barley_cross_has_planted_verges_between_the_fields_and_the_village() {
        let board = Board::new(0);
        let core = board.site_reservations(1).0;
        let mut geo = Geometry::default();
        board.terraces(&mut geo);
        let mut area = 0.;
        for tri in geo.land.points.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|v| Vec3::from(v).xz() * board.scale);
            let centre = (a + b + c) / 3.;
            if core.inflate(240.).contains(centre)
                && !core.contains(centre)
                && is_verge_base(&board, tri)
            {
                assert!(!board.farm_reservations().iter().any(|f| f.contains(centre)));
                assert!(!near_lane(board.map, centre, true, 0.));
                assert!(!near_lane(board.map, centre, false, 0.));
                area += (b - a).perp_dot(c - a).abs() * 0.5;
            }
        }
        println!("Barley Cross has {area:.0} square metres of planted verges");
        assert!(area > 10_000.);
    }

    // Only count the base layer, once. Exclude trees, paths and crops.
    fn is_verge_base(board: &Board, tri: &[[f32; 3]; 3]) -> bool {
        tri.iter().all(|&[x, y, z]| {
            ((y - board.surface(vec2(x, z))) * board.scale - VERGE_LIFT).abs() < 0.002
        })
    }

    #[test]
    fn ordinary_town_verges_have_land_use_between_the_trees() {
        let board = Board::new(0);
        let bounds = [
            vec2(0., 0.),
            vec2(0., 130.),
            vec2(180., 170.),
            vec2(205., 0.),
        ]
        .map(|p| p / board.scale);
        for seed in 1..6 {
            let mut land = Batch::default();
            board.verge(&mut land, Settlement::Fortress, bounds, seed);
            let mut coverage = 0.;
            for vertices in land.points.as_chunks::<3>().0 {
                let [a, b, c] = vertices.map(Vec3::from);
                if is_verge_base(&board, vertices) {
                    coverage += (b - a).cross(c - a).y * board.scale.powi(2) * 0.5;
                }
            }
            assert!(
                coverage > 20_000.,
                "only {coverage} square metres of planted ground"
            );
            assert!(land.points.len() / 3 < 180);
        }
    }

    #[test]
    fn allotments_follow_the_street_ends_at_weirbridge() {
        let board = Board::new(0);
        let mut land = Batch::default();
        board.outskirts(&mut land, 17);
        let blocks = board.layout(17).blocks;
        for &[x, _, z] in &land.points {
            let p = vec2(x, z) * board.scale;
            let adjacent = blocks.iter().any(|b| {
                let r = envelope(b.edge.map(|q| q * board.scale));
                p.distance(p.clamp(r.min, r.max)) < 355.
            });
            assert!(adjacent, "detached landscaping at {p}");
        }
    }

    #[test]
    fn every_urban_centre_has_a_clear_planted_or_working_fringe() {
        for index in 0..maps::COUNT {
            let board = Board::new(index);
            let mut mesh = Geometry::default();
            board.terraces(&mut mesh);
            println!(
                "{} • {} field and fringe triangles",
                board.map.name,
                mesh.land.points.len() / 3
            );
            for (id, site) in board.map.buildings.iter().enumerate() {
                if site.settlement.is_farm() {
                    continue;
                }
                let core = board.site_reservations(id).0;
                let mut trees = 0;
                for &[x, y, z] in &mesh.land.points {
                    let p = vec2(x, z) * board.scale;
                    if core.inflate(350.).contains(p) && !core.contains(p) {
                        assert!(board.map.shore(p.into()) > 0.);
                        assert!(
                            !near_lane(board.map, p, true, 0.)
                                && !near_lane(board.map, p, false, 0.)
                        );
                        if (y - board.surface(vec2(x, z))) * board.scale > 6. {
                            trees += 1;
                        }
                    }
                }
                assert!(trees >= 20, "{} has empty outskirts", site.name);
            }
        }
    }

    #[test]
    fn fields_border_the_grain_village_on_all_sides() {
        let b = Board::new(0);
        let (core, _, _) = b.site_reservations(1);
        for dir in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            let edge = core.center() + dir * core.half_size();
            let nearest = b
                .fields()
                .iter()
                .flat_map(|p| p.bounds)
                .map(|p| p * b.scale - edge)
                .filter(|delta| delta.dot(dir) >= 0.)
                .map(|delta| delta.length())
                .fold(f32::MAX, f32::min);
            assert!(nearest < 195., "{dir} closest plot is {nearest}m away");
        }
    }

    #[test]
    fn parcels_are_farm_owned_and_stay_off_roads_and_water() {
        for index in 0..maps::COUNT {
            let b = Board::new(index);
            let mut counts = vec![0; b.map.buildings.len()];
            for plot in b.fields() {
                let p = plot.at(0.5, 0.5) * b.scale;
                let owner = b
                    .map
                    .buildings
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        p.distance_squared(a.pos.into())
                            .total_cmp(&p.distance_squared(b.pos.into()))
                    })
                    .unwrap()
                    .0;
                assert!(b.map.buildings[owner].settlement.is_farm());
                counts[owner] += 1;
                let area = envelope(plot.bounds.map(|p| p * b.scale));
                assert!(!b.rail_intersects(area, 15.));
                assert!(!b.water_lane_intersects(area));
                if let Some([p, q]) = plot.track {
                    assert!(!b.rail_intersects(Rect::from_corners(p * b.scale, q * b.scale), 12.));
                }
                for i in 0..=10 {
                    for j in 0..=10 {
                        let p = plot.at(i as f32 * 0.1, j as f32 * 0.1) * b.scale;
                        assert!(b.map.shore(p.into()) > 0.);
                        assert!(b.map.park_at(p.into()).is_none());
                        assert!(!near_lane(b.map, p, true, 0.) && !near_lane(b.map, p, false, 0.));
                    }
                }
            }
            assert!(b.fields().iter().any(|plot| plot.track.is_some()));
            for (i, n) in counts.iter().enumerate() {
                if b.map.buildings[i].settlement.is_farm() {
                    assert_eq!(
                        farm_counts(index, i),
                        (
                            b.map.districts(b.id).farm_homes(i, &[]).len(),
                            b.farmyards(i).len(),
                            *n
                        )
                    );
                }
            }
        }
    }

    #[test]
    fn fields_per_house() {
        for map in 0..maps::COUNT {
            let board = Board::new(map);
            let mut assigned = 0;
            let mut homes = 0;
            let mut min = usize::MAX;
            let mut max = 0;
            for (id, site) in board
                .map
                .buildings
                .iter()
                .enumerate()
                .filter(|(_, site)| site.settlement.is_farm())
            {
                let (village, outlying, fields) = farm_counts(map, id);
                let houses = village + outlying;
                assert!(houses > 0);
                let first = assigned;
                let mut holdings = board.farms().holdings[id].clone();
                holdings.sort_by_key(|range| range.start);
                for holding in holdings {
                    min = min.min(holding.len());
                    max = max.max(holding.len());
                    assert!(
                        (5..=50).contains(&holding.len()),
                        "{} has {} fields at one house",
                        site.name,
                        holding.len()
                    );
                    assert_eq!(holding.start, assigned);
                    assigned = holding.end;
                }
                assert_eq!(assigned - first, fields);
                homes += houses;
                println!("Farm {} • {houses} houses • {fields} fields", site.name);
            }
            assert_eq!(assigned, board.fields().len());
            assert_eq!(min, 5, "{} lacks small holdings", board.map.name);
            assert!(max >= 20, "{} lacks large farms", board.map.name);
            println!(
                "{} • {homes} homes • {assigned} fields • {min}–{max} per house",
                board.map.name
            );
        }
    }

    #[test]
    fn each_field_is_a_distinct_piece_of_land() {
        // Each candidate is convex and clockwise. Any edge with all
        // corners of the other field outside separates the two plots.
        fn separated(a: [Vec2; 4], b: [Vec2; 4]) -> bool {
            a.into_iter().enumerate().any(|(i, p)| {
                let normal = (a[(i + 1) % 4] - p).perp();
                b.iter().all(|&q| normal.dot(q - p) > 0.)
            })
        }
        for map in 0..maps::COUNT {
            let board = Board::new(map);
            let plots = board.fields();
            let boxes: Vec<_> = plots.iter().map(|f| envelope(f.bounds)).collect();
            for (i, p) in plots.iter().enumerate() {
                let [a, b, c, d] = p.bounds;
                let area = (a - c).perp_dot(b - d).abs() * board.scale.powi(2) * 0.5;
                assert!(
                    area > 1500.,
                    "{} has a tiny field at {a}, {area} m²",
                    board.map.name
                );
                for (j, q) in plots[..i].iter().enumerate() {
                    if boxes[i].intersect(boxes[j]).area() > 0. {
                        assert!(
                            separated(p.bounds, q.bounds) || separated(q.bounds, p.bounds),
                            "overlap at {a}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn orchard_detail_stays_within_the_tile_budget() {
        for map in 0..maps::COUNT {
            let mut board = Board::new(map);
            board.close_detail = true;
            let tiles: std::collections::HashSet<_> = board
                .fields()
                .iter()
                .filter(|f| f.crop == Settlement::Orchard)
                .map(|f| (f.at(0.5, 0.5) * 0.5).floor().as_ivec2())
                .collect();
            for tile in tiles {
                let mut geo = Geometry::default();
                board.farm_detail(&mut geo, tile);
                let triangles = geo.land.points.len() / 3;
                assert!(
                    (1..150_000).contains(&triangles),
                    "{} orchard tile {tile} has {triangles} triangles",
                    board.map.name
                );
            }
        }
    }
}

#[test]
fn farmhouses_are_scattered_among_the_fields() {
    for map in 0..maps::COUNT {
        let b = Board::new(map);
        let mut homes = 0;
        let mut silos = 0;
        for (id, site) in b.map.buildings.iter().enumerate() {
            if !site.settlement.is_farm() {
                continue;
            }
            let core = b.site_reservations(id).0.inflate(24.);
            for yard in b.farmyards(id) {
                homes += 1;
                let (bins, n, r, _) = yard.bins();
                silos += 2 * n;
                if site.name == "Barley Cross" {
                    println!("Barley Cross yard {} • {:?}", yard.variant, yard.centre);
                }
                assert!(b.map.shore(yard.centre.into()) > 0.);
                let occupied = Rect::from_center_size(yard.centre, vec2(117., 90.) * yard.scale);
                assert!(!b.rail_intersects(occupied, 15.) && !b.water_lane_intersects(occupied));
                for p in yard.buildings() {
                    assert!(
                        !b.map.walkable(p.centre.into()),
                        "walkable {} building at {}",
                        site.name,
                        p.centre
                    );
                    assert!(
                        occupied.contains(p.centre + p.footprint * 0.5)
                            && occupied.contains(p.centre - p.footprint * 0.5)
                    );
                }
                for i in 0..n {
                    let x = (i as f32 - (n - 1) as f32 * 0.5) * (r * 2. + 3.);
                    for row in [-1., 1.] {
                        let p = bins + vec2(x, row * (r + 4.5));
                        assert!(!b.map.walkable(p.into()));
                    }
                }
                let mut near = false;
                for f in b.fields() {
                    let points = f.bounds.map(|p| p * b.scale);
                    let bounds = envelope(points);
                    near |= bounds.inflate(180.).contains(yard.centre);
                    if bounds.intersect(occupied).area() > 0. {
                        assert!(
                            (0..4).any(|i| {
                                let n = (points[(i + 1) % 4] - points[i]).perp();
                                n.dot(yard.centre - points[i]) > n.abs().dot(occupied.half_size())
                            }),
                            "a field overlaps the farm at {}",
                            yard.centre
                        );
                    }
                }
                assert!(near);
            }
            let outside = b
                .map
                .districts(b.id)
                .farm_homes(id, b.farmyards(id))
                .into_iter()
                .filter(|&p| !core.contains(p * b.scale))
                .count();
            assert!(
                outside >= 3,
                "{} has {outside} homes among the fields",
                site.name
            );
        }
        println!(
            "{} • {homes} outlying houses • {silos} field silos",
            b.map.name
        );
    }
}

#[test]
fn orchard_trunks_and_windbreaks_obstruct_movement() {
    for index in 0..maps::COUNT {
        let board = Board::new(index);
        for field in board.fields() {
            let [a, b, _, _] = field.bounds;
            let n = ((b - a).length() * board.scale / 42.) as usize;
            if n > 1 {
                let p = a.lerp(b, 1. / n as f32);
                assert!(
                    !board.map.walkable(board.pos(p)),
                    "walkable windbreak at {p}"
                );
            }
            let n = ((b - a).length() * board.scale / 15.) as usize;
            if field.crop == Settlement::Orchard && field.rows > 1 && n > 1 {
                let p = field.at(1. / field.rows as f32, 1. / n as f32);
                assert!(!board.map.walkable(board.pos(p)), "walkable orchard at {p}");
            }
        }
    }
}

#[test]
fn the_six_yards_use_distinct_shed_plans_and_roof_finishes() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut palettes = std::collections::HashSet::new();
        let mut plans = std::collections::HashSet::new();
        for &gate in b.map.entries.iter().flatten() {
            let mut geo = Geometry::default();
            b.yard_at_gate(&mut geo, Vec2::from(gate) / b.scale, gate[0].signum());
            let mut roofs = std::collections::BTreeSet::new();
            let mut plan = vec![];
            for (triangle, colours) in geo
                .land
                .points
                .as_chunks::<3>()
                .0
                .iter()
                .zip(geo.land.colors.as_chunks::<3>().0)
            {
                let [a, b1, c] = triangle.map(Vec3::from);
                if (b1 - a).cross(c - a).y * b.scale * b.scale > 1800.
                    && (a.y - b.surface((a + c).xz() * 0.5)) * b.scale > 17.
                {
                    roofs.insert(colours[0].map(f32::to_bits));
                    let relative = (a + b1 + c).xz() * (b.scale / 3.) - Vec2::from(gate);
                    plan.push(relative.abs().round().as_ivec2());
                }
            }
            assert!(
                roofs.len() >= 5,
                "{} has only {} roof colours",
                b.map.name,
                roofs.len()
            );
            assert!(palettes.insert(roofs));
            assert!(plans.insert(plan), "duplicate loading yard at {gate:?}");
        }
    }
}
