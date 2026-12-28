//! Field ownership, crops and street verges. Farm buildings and plantings
//! come from the same survey used for movement and sight.
use super::*;
use maps::districts::{Farmyard, Field, fit_parcel};
use std::ops::Range;
mod freight;
mod fringe;

const VERGE_LIFT: f32 = 0.124;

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
                    // A long wing has one purpose, with occasional older
                    // warehouses interspersed along its service lane.
                    if !(row as u32 + wing % 3).is_multiple_of(3) || key & 3 == 0 {
                        self.dispatch_shed(
                            geo,
                            dispatch::Shed {
                                base,
                                width: w,
                                metal,
                                front: dir,
                                seed: key,
                            },
                        );
                    } else {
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
            if plot.crop == Settlement::Orchard {
                self.orchard_floor(land, plot, paint);
            } else {
                self.crop(land, plot.bounds, 0.10, paint);
            }
            if let Some([a, b]) = plot.track {
                let side = (b - a).normalize().perp() / self.scale;
                self.drape(
                    land,
                    [a - side * 3.1, a + side * 3.1, b + side * 5., b - side * 5.],
                    0.19,
                    if self.id == 3 { 0x7e8e98 } else { 0xa39068 },
                );
                // Soft fan at the lane mouth, twin ruts through the gate.
                for s in [-1., 1.] {
                    let offset = side * s;
                    self.drape(
                        land,
                        [
                            a + offset * 0.94,
                            a + offset * 2.14,
                            b + offset * 2.7,
                            b + offset * 1.3,
                        ],
                        0.211,
                        if self.id == 3 { 0x444453 } else { 0x6a5844 },
                    );
                }
            }
            let mut row = |along: f32, w: f32, h, colour| {
                let half = w / (plot.width * 2.);
                self.crop(land, plot.strip(along - half, along + half), h, colour);
            };
            let verge = verge_width(plot);
            let grass = mix(paint, self.paint.pine[0], 0.34);
            row(verge * 0.5, plot.width * verge, 0.14, grass);
            if plot.crop == Settlement::Orchard {
                for k in 1..plot.rows {
                    let (bed, cover) = orchard_bed(plot, k, self.scale);
                    self.orchard_furrow(land, bed, paint, mix(paint, 0x403923, cover));
                }
            } else if plot.crop != Settlement::Dairy {
                for k in 1..plot.rows {
                    let u = k as f32 / plot.rows as f32;
                    row(u, 4.2, 0.17, tint(paint, 0.81));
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
        // A farm's clearing is reserved even in a wooded valley. Use
        // the same inset from the treeline as the field survey.
        let clearing =
            Rect::from_center_size(site.pos.into(), site.clearing().into()).inflate(-65.);
        let fields: Vec<_> = self
            .farm_reservations()
            .iter()
            .filter(|f| f.intersect(vicinity).area() > 0.)
            .collect();
        let farm = site.settlement.is_farm();
        let mut verges = if farm {
            self.collection_sites(id, &layout, None)
        } else {
            Vec::new()
        };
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
                        || clearing.contains(p)
                        || self.map.cover(p.into()) < maps::WOODLAND_THRESHOLD)
            })
        };
        // Farm streets can face an empty corner of a cross-shaped village.
        // Leave the full street clear and fit a pen on the opposite side.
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
                let inward = out.dot(start - Vec2::from(site.pos)) < 0.;
                if inward && !farm {
                    continue;
                }
                let width = if farm { 120. } else { 315. };
                let count = (start.distance(end) / width).ceil() as usize;
                for i in 0..count {
                    let seed = id * 7 + side * 13 + i * 17 + index * 11;
                    if seed.is_multiple_of(6) && !farm {
                        continue;
                    }
                    // Narrow at the town perimeter, varied at the outer edge.
                    let at = |k: f32, depth: f32| {
                        let depth = if farm { depth * 0.45 } else { depth };
                        let offset = if inward { 16. } else { 0. };
                        start.lerp(end, (i as f32 + k) / count as f32) + out * (offset + depth)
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
                    // Kitchen gardens can fit short headlands where a
                    // combine-sized field would not fit. Trim the far
                    // corners first to keep the gate facing the street.
                    let fitted = if farm {
                        let [a, b, c, d] = bounds;
                        [(0., 1.), (0.06, 0.69), (0.16, 0.55), (0.23, 0.41)]
                            .into_iter()
                            .find_map(|(trim, depth)| {
                                let l = a.lerp(d, trim);
                                let r = d.lerp(a, trim);
                                let tip = l.lerp(b.lerp(c, trim), depth);
                                let end = r.lerp(c.lerp(b, trim), depth);
                                let candidate = [l, tip, end, r];
                                (l.distance(tip).min(r.distance(end)) > 23.
                                    && l.distance(r) > 32.
                                    && clear(candidate, &verges))
                                .then_some(candidate)
                            })
                    } else if freight::is_yard(site.settlement, seed) {
                        // Keep the original street-facing edge. fit_parcel
                        // may rotate a plot to trim it beside another lot.
                        let frontage = |p: [Vec2; 4]| {
                            (0..4).find(|&i| {
                                let front = |p: Vec2| (p - start).dot(out).abs() < 0.01;
                                front(p[i]) && front(p[(i + 3) % 4])
                            })
                        };
                        fit_parcel(bounds, |p| frontage(p).is_some() && clear(p, &verges)).and_then(
                            |mut p| {
                                let corner = frontage(p)?;
                                p.rotate_left(corner);
                                Some(p)
                            },
                        )
                    } else {
                        fit_parcel(bounds, |p| clear(p, &verges))
                    };
                    if let Some(points) = fitted {
                        // The exchanges share a public green with the station.
                        // The pedestrian walks take the place of paddocks.
                        if self.id == 4
                            && points.iter().any(|p| {
                                let q = p.abs() * (water::METRES / self.scale);
                                q.x < 1060. && q.y < 800.
                            })
                        {
                            continue;
                        }
                        verges.push(envelope(points));
                        if farm {
                            // Bridge the strip of grass left between the
                            // allotment gate and the village perimeter.
                            let gate = points[0].lerp(points[3], 0.28 + 0.09 * (seed % 6) as f32);
                            let end = gate - out * (out.dot(gate - start) + 15.);
                            let mid =
                                gate.lerp(end, 0.45) + out.perp() * ((seed % 5) as f32 - 2.) * 1.4;
                            let edge = out.perp();
                            let [rut, centre] = match self.id {
                                3 => [0x72808a, 0xaebfc6],
                                2 => [0x996241, 0x996f4a],
                                _ => [0xbf9b68, 0x826948],
                            };
                            // A flared gravel throat meets the actual road;
                            // two wheel marks narrow at the gateposts.
                            let start = land.points.len();
                            for (a, b, lo, hi) in [(gate, mid, 3.5, 4.4), (mid, end, 4.4, 7.2)] {
                                self.drape(
                                    land,
                                    [a - edge * lo, b - edge * hi, b + edge * hi, a + edge * lo]
                                        .map(|v| v / self.scale),
                                    0.202,
                                    centre,
                                );
                                for (l, r, ink) in [(-3., -1.1, rut), (1.1, 3., rut)] {
                                    self.drape(
                                        land,
                                        [a + edge * l, b + edge * l, b + edge * r, a + edge * r]
                                            .map(|v| v / self.scale),
                                        0.223,
                                        ink,
                                    );
                                }
                            }
                            land.gravel(start, self.id);
                        }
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
        let yard = freight::is_yard(kind, seed);
        let spoil = matches!(kind, Steelworks | Works);
        let planted = matches!(kind, Market | Mill | Exchange | Abbey) && seed.is_multiple_of(2);
        let ground = if yard {
            if spoil { 0x624c42 } else { 0x524f4f }
        } else if self.id == 3 {
            0x7b8c99
        } else {
            mix(0x657349, self.paint.floor[seed % 3], 0.46)
        };
        let colour = tint(ground, 0.87 + 0.1 * (seed % 4) as f32);
        self.fringe_soil(land, [a, b, c, d], colour);
        if kind.is_farm() && self.id != 0 {
            self.stockyard(land, [a, b, c, d], seed);
            return;
        }
        if yard {
            self.loading_yard(land, [a, b, c, d], spoil, seed);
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
            let path = if kind.is_farm() {
                (3.1 * u / a.distance(d)).min(0.053)
            } else {
                0.014
            };
            patch(land, split - path, split + path, 0., 0.88, 0.16, 0x948567);
            patch(land, 0.03, 0.97, 0.87, 0.93, 0.18, self.paint.pine[0]);
            // The farm survey already supplies its windbreaks. Keep the
            // remaining space between buildings and crops low and open.
            if kind.is_farm() {
                if self.id == 0 && a.distance(d) > 30. * u {
                    let width = (a.distance(d) * self.scale).min(112.);
                    // A vineyard, a cut flower bed or a pair of low
                    // polytunnels share the same worn central lane.
                    for (side, (l, r)) in [(0.045, split - 0.058), (split + 0.058, 0.955)]
                        .into_iter()
                        .enumerate()
                    {
                        let count = (((r - l) * width / 8.).round() as usize).clamp(1, 6);
                        let step = (r - l) / count as f32;
                        let key = woods::pattern(ivec2(seed as i32, side as i32));
                        let covered = key % 3 == 1;
                        let crop = [0x3f5a34, 0x717332, 0x536736, 0x915634][key as usize % 4];
                        let soil = mix(0x664831, ground, 0.25);
                        patch(land, l, r, 0.09, 0.82, 0.167, soil);
                        for row in 0..count {
                            let x = l + (row as f32 + 0.5) * step;
                            let span = step * 0.37;
                            let near = 0.14 + 0.045 * ((seed + row) % 3) as f32;
                            let far = 0.78 - 0.03 * ((seed + row * 3) % 4) as f32;
                            let cloche = covered && row < 2;
                            let hue = if cloche {
                                0xa8c0b9
                            } else {
                                tint(crop, 0.9 + 0.12 * (row % 3) as f32)
                            };
                            let h = if cloche {
                                3.6
                            } else {
                                1.65 + 0.28 * (row % 3) as f32
                            };
                            let profile = |v: f32| {
                                [-1., -0.46, 0.46, 1.].map(|s: f32| {
                                    let p = at(x + span * s, v);
                                    point(
                                        p,
                                        self.surface(p) + u * if s.abs() > 0.5 { 0.18 } else { h },
                                    )
                                })
                            };
                            let front = profile(near);
                            let rear = profile(far);
                            for k in 0..3 {
                                let shade = if k == 1 { hue } else { tint(hue, 0.74) };
                                land.quad(front[k], rear[k], rear[k + 1], front[k + 1], shade);
                                // A low bank of leaves trails into the soil
                                // at either end of an uncovered planting.
                                if !cloche {
                                    let tip = |t| {
                                        let p = at(x, t);
                                        point(p, self.surface(p) + 0.18 * u)
                                    };
                                    land.tri(
                                        front[k],
                                        front[k + 1],
                                        tip(near - 0.04),
                                        tint(shade, 0.85),
                                    );
                                    land.tri(
                                        rear[k],
                                        tip(far + 0.04),
                                        rear[k + 1],
                                        tint(shade, 0.84),
                                    );
                                }
                            }
                            if cloche {
                                for t in [0.15, 0.5, 0.85] {
                                    let rib = |j: usize, k: f32| {
                                        front[j].lerp(rear[j], t + k) + Vec3::Y * 0.11 * u
                                    };
                                    for k in 0..3 {
                                        land.quad(
                                            rib(k, 0.),
                                            rib(k, 0.022),
                                            rib(k + 1, 0.022),
                                            rib(k + 1, 0.),
                                            0xe5e2ce,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    for i in 0..7 {
                        let k = woods::pattern(ivec2(seed as i32, i));
                        if k.is_multiple_of(4) {
                            continue;
                        }
                        let p = at(0.09 + 0.135 * i as f32, 0.90);
                        let green = if k & 1 == 0 { 0x43562d } else { 0x536733 };
                        let h = 2.4 + woods::byte(k, 1) * 2.1;
                        land.taper(point(p, self.surface(p)), 2.9 * u, 1.7 * u, h * u, 5, green);
                    }
                    for s in [-1., 1.] {
                        let p = at(split, 0.) + (d - a).normalize() * s * 4.45 * u;
                        land.block(
                            point(p, self.surface(p) + 1.3 * u),
                            vec3(1.4, 4.1, 1.4) * u,
                            0x584939,
                        );
                        land.block(
                            point(p, self.surface(p) + 3.48 * u),
                            vec3(1.55, 0.35, 1.55) * u,
                            0xc6ab79,
                        );
                        let stop = at(if s < 0. { 0.045 } else { 0.955 }, 0.03);
                        self.fence(land, [p, stop], Fence::Braced, seed as u32, None);
                    }
                }
                return;
            }
            for k in 0..6 {
                let key = woods::pattern(ivec2(k as i32, seed as i32));
                if key.is_multiple_of(5) {
                    continue;
                }
                let p = at(
                    split - 0.043 - woods::byte(key, 0) * 0.025,
                    0.11 + 0.13 * k as f32 + woods::byte(key, 2) * 0.06,
                );
                let height = (9. + woods::byte(key, 1) * 7.) * u;
                self.windbreak(land, p, height, k % 2);
            }
        }
        // Screen service yards and tie both paddocks together. Stagger
        // heights and intervals so neighbouring boundaries don't repeat.
        for k in 0..10 {
            let noise = woods::pattern(ivec2(seed as i32, k));
            if k == (seed % 9) as i32 || noise.is_multiple_of(6) {
                continue;
            }
            let p = at(
                (k as f32 + 0.2 + woods::byte(noise, 0) * 0.6) / 10.,
                0.84 + 0.11 * woods::byte(noise, 1),
            );
            let h = (8. + 11. * woods::byte(noise, 2)) * u;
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
                        // The survey fixes every trunk. Vary the pruning
                        // and leaf cover independently of the row number.
                        let key = woods::pattern((p * self.scale).round().as_ivec2());
                        // Neighbouring trees mature together. Young replacements
                        // still mark the surveyed trunk even in an older stand.
                        let stand = woods::pattern((p * (self.scale / 64.)).floor().as_ivec2());
                        let growth = if key.is_multiple_of(13) {
                            0.61
                        } else {
                            0.81 + 0.32 * woods::byte(stand, 2) + 0.20 * woods::byte(key, 1)
                        };
                        let shade = [0x475735, 0x666e34, 0x425436, 0x786334]
                            [(plot.index + (stand % 4) as usize) % 4];
                        self.plant_tree(
                            &mut geo.land,
                            p,
                            (2. + (1. + 0.46 * woods::byte(key, 2)) * radius * growth) * u,
                            radius * growth * u,
                            mix(
                                shade,
                                0x95a54d,
                                0.29 * woods::byte(key, 0) + 0.03 * size as f32,
                            ),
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
                Settlement::Grain if self.id == 2 => {
                    self.basin_harvest(&mut geo.land, plot);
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

// Stop the cultivated soil short of both ends. The first and last
// surveyed trees are at least 15 m from the turning strips.
fn orchard_bed(plot: &Field, row: usize, scale: f32) -> ([Vec2; 4], f32) {
    let key = woods::pattern(ivec2(plot.index as i32, row as i32));
    let u = row as f32 / plot.rows as f32;
    let length = plot.at(u, 0.).distance(plot.at(u, 1.)) * scale;
    let section = |channel| {
        let t = (5. + 7. * woods::byte(key, channel)) / length;
        let v = if channel == 0 { t } else { 1. - t };
        let width = (1.4 + 2. * woods::byte(key, channel + 2)) / plot.width;
        [plot.at(u - width, v), plot.at(u + width, v)]
    };
    let [a, d] = section(0);
    let [b, c] = section(1);
    (
        [a, b, c, d],
        0.14 + 0.37 * woods::byte(key.rotate_left(4), 0),
    )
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
    fn marlfield_garden_tracks_widen_at_the_street() {
        let b = Board::new(0);
        let id = b
            .map
            .buildings
            .iter()
            .position(|site| site.name == "Marlfield")
            .unwrap();
        let mut land = Batch::default();
        b.outskirts(&mut land, id);
        let mut mouths = 0;
        for vertices in land.points.as_chunks::<3>().0 {
            let [a, b1, c] = vertices.map(Vec3::from);
            let raised = [a, b1, c].iter().all(|v| {
                let h = (v.y - b.surface(v.xz())) * b.scale;
                (0.19..0.35).contains(&h)
            });
            if raised && (b1 - a).cross(c - a).y * b.scale * b.scale > 50. {
                mouths += 1;
            }
        }
        assert!(mouths >= 4, "only {mouths} broad gate triangles");
    }

    #[test]
    fn cultivated_soil_tapers_at_the_ends_of_the_orchard_rows() {
        let b = Board::new(1);
        let plot = b
            .fields()
            .iter()
            .find(|p| p.crop == Settlement::Orchard && p.rows >= 5)
            .unwrap();
        let [a, b1, c, d] = orchard_bed(plot, 1, b.scale).0;
        let mut geo = Geometry::default();
        b.terraces(&mut geo);
        for tip in [a.midpoint(d), b1.midpoint(c)] {
            assert!(
                geo.land.points.iter().any(|&[x, y, z]| {
                    let p = vec2(x, z);
                    p.distance(tip) * b.scale < 0.08
                        && ((y - b.surface(p)) * b.scale - 0.17).abs() < 0.002
                }),
                "square end on orchard row at {tip}"
            );
        }
    }

    #[test]
    fn barley_cross_allotments_have_low_rows_clear_of_the_shared_lane() {
        let board = Board::new(0);
        let bounds =
            [Vec2::ZERO, vec2(0., 64.), vec2(80., 64.), vec2(80., 0.)].map(|v| v / board.scale);
        for seed in 1..=5 {
            let mut land = Batch::default();
            board.verge(&mut land, Settlement::Grain, bounds, seed);
            let split = 80. * (0.28 + 0.09 * (seed % 6) as f32);
            let mut raised = 0;
            for &[x, y, z] in &land.points {
                let p = vec2(x, z);
                let lift = (y - board.surface(p)) * board.scale;
                let at = p * board.scale;
                if (6.0..51.).contains(&at.y) && lift > 1. {
                    assert!((at.x - split).abs() > 2. && lift < 5.);
                    raised += 1;
                }
            }
            assert!(raised > 12, "empty field {seed}");
            assert!(land.points.len() / 3 < 520);
        }
    }

    #[test]
    fn tank_farm_freight_drives_reach_the_street_at_separate_gates() {
        let board = Board::new(1);
        let id = board
            .map
            .buildings
            .iter()
            .position(|site| site.name == "Tank Farm")
            .unwrap();
        let blocks: Vec<_> = board
            .layout(id)
            .blocks
            .iter()
            .map(|b| envelope(b.edge.map(|p| p * board.scale)))
            .collect();
        let mut land = Batch::default();
        board.outskirts(&mut land, id);
        let mut gates: Vec<Vec2> = Vec::new();
        for &[x, y, z] in &land.points {
            let p = vec2(x, z) * board.scale;
            let h = (y - board.surface(vec2(x, z))) * board.scale;
            if (0.12..0.25).contains(&h)
                && blocks
                    .iter()
                    .any(|r| p.distance(p.clamp(r.min, r.max)) < 2.)
                && gates.iter().all(|g| g.distance(p) > 28.)
            {
                gates.push(p);
            }
        }
        assert!(
            gates.len() >= 3,
            "isolated loading bays, only {gates:?} connect"
        );
    }

    #[test]
    fn drift_pasture_has_low_working_yards_on_both_sides_of_the_road() {
        let board = Board::new(3);
        let id = board
            .map
            .buildings
            .iter()
            .position(|b| b.name == "Drift Pasture")
            .unwrap();
        let mut land = Batch::default();
        board.outskirts(&mut land, id);
        let centre = Vec2::from(board.map.buildings[id].pos);
        let mut sides = [0; 2];
        for &[x, y, z] in &land.points {
            let p = vec2(x, z) * board.scale;
            let h = (y - board.surface(vec2(x, z))) * board.scale;
            if h > 1. {
                assert!(h < 6., "lost sight across the paddock at {p}");
                assert!(!near_lane(board.map, p, true, 0.) && !near_lane(board.map, p, false, 0.));
                assert!(!board.farm_reservations().iter().any(|f| f.contains(p)));
                // Look south of the cross street, where the broad lots
                // on either side of the dairy used to be bare snow.
                let offset = p - centre;
                if offset.y > 0. && offset.y < 180. && offset.x.abs() > 100. {
                    sides[usize::from(offset.x > 0.)] += 1;
                }
            }
        }
        assert!(
            sides.into_iter().all(|n| n >= 12),
            "empty snowfield on one side of {centre} ({sides:?})"
        );
    }

    #[test]
    fn low_farm_fringe_stays_clear_of_roads_fields_and_collection_points() {
        for index in 0..maps::COUNT {
            let board = Board::new(index);
            for (id, site) in board.map.buildings.iter().enumerate() {
                if !site.settlement.is_farm() {
                    continue;
                }
                let mut land = Batch::default();
                board.outskirts(&mut land, id);
                let reserved = board.collection_sites(id, &board.layout(id), None);
                let mut max_height = 0.0_f32;
                for &[x, y, z] in &land.points {
                    let p = vec2(x, z) * board.scale;
                    let height = (y - board.surface(vec2(x, z))) * board.scale;
                    if height < 0.5 {
                        continue;
                    }
                    max_height = max_height.max(height);
                    assert!(
                        !near_lane(board.map, p, true, 0.)
                            && !near_lane(board.map, p, false, 0.)
                            && !reserved
                                .iter()
                                .chain(board.farm_reservations())
                                .any(|r| r.contains(p)),
                        "obstruction at {} {p}",
                        site.name
                    );
                }
                assert!(
                    (1.0..8.).contains(&max_height),
                    "{} fringe height {max_height}",
                    site.name
                );
            }
        }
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

#[test]
fn orchard_beds_leave_unpainted_turning_space_on_both_headlands() {
    let board = Board::new(1);
    let mut count = 0;
    for plot in board
        .fields()
        .iter()
        .filter(|p| p.crop == Settlement::Orchard)
    {
        let mut widths = std::collections::BTreeSet::new();
        for k in 1..plot.rows {
            let [a, b, c, d] = orchard_bed(plot, k, board.scale).0;
            let mid = k as f32 / plot.rows as f32;
            let inset = a.midpoint(d).distance(plot.at(mid, 0.)) * board.scale;
            let end = b.midpoint(c).distance(plot.at(mid, 1.)) * board.scale;
            assert!((4.0..14.).contains(&inset) && (4.0..14.).contains(&end));
            widths.insert((a.distance(d) * board.scale * 10.).round() as u32);
        }
        if widths.len() > 1 {
            count += 1;
        }
    }
    assert!(count > 2);
}

#[test]
fn royal_quarter_replaces_isolated_paddocks_with_public_walks() {
    let board = Board::new(4);
    let mut geo = Geometry::default();
    board.terraces(&mut geo);
    assert!(
        geo.land.points.iter().all(|&[x, _, z]| {
            let p = vec2(x, z) * water::METRES;
            p.abs().x > 750. || p.abs().y > 458.
        }),
        "allotment in the capital green"
    );
}
