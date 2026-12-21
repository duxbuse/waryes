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

pub(crate) fn farm_counts(map: usize, id: usize) -> (usize, usize) {
    let houses = &Board::new(map).farms().holdings[id];
    (houses.len(), houses.iter().map(Range::len).sum())
}

impl Board {
    pub(super) fn yard_at_gate(&self, geo: &mut Geometry, origin: Vec2, side: f32) {
        let u = self.scale.recip();
        let at = |x: f32, z: f32| origin + vec2(x * side, z) * u;
        for dir in [-1., 1.] {
            let slab = |mesh: &mut Batch, x: f32, y: f32, w: f32, d: f32, paint| {
                self.drape(
                    mesh,
                    [
                        at(x, y * dir),
                        at(x, (y + d) * dir),
                        at(x + w, (y + d) * dir),
                        at(x + w, y * dir),
                    ],
                    0.16,
                    paint,
                );
            };
            slab(&mut geo.land, 160., 14., 20., 100., 0x62616a);
            slab(&mut geo.land, 630., 14., 20., 100., 0x62616a);
            slab(&mut geo.land, 32., 114., 755., 441., 0x514e51);
            for row in 0..3 {
                let z = row as f32 * 124. + 159.;
                for (x, w) in [
                    (99., 56.),
                    (229., 64.),
                    (365., 42.),
                    (512., 52.),
                    (675., 60.),
                ] {
                    let p = at(x, z * dir);
                    let base = point(p, self.surface(p));
                    let roof = Vec3::Y * (18. * u);
                    geo.land.block(base, vec3(w, 35., 54.) * u, 0x43434a);
                    geo.land.block(
                        base + roof,
                        vec3(w + 2., 1.7, 56.) * u,
                        tint(self.paint.roof, 1. + 0.1 * row as f32),
                    );
                    for i in [-1., 1.] {
                        let p = at(x + w * i * 0.58, z * dir + 28.);
                        let post = point(p, self.surface(p));
                        geo.land
                            .taper(post, 0.64 * u, 0.28 * u, 16. * u, 4, 0x393840);
                        geo.fire
                            .block(post + Vec3::Y * 16. * u, vec3(2.4, 1.6, 2.4) * u, 0xffb36d);
                    }
                }
                for i in 0..20 {
                    let p = at(90. + i as f32 * 32., (z + 63.) * dir);
                    let c = [0x884b32, 0x66716e, 0x524b41, 0x393942][(i + row) % 4];
                    geo.land
                        .block(point(p, self.surface(p) + u), vec3(12., 6., 4.) * u, c);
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
            let paint = tint(paint, plot.shade);
            let land = &mut geo.land;
            self.drape(land, plot.bounds, 0.10, paint);
            if let Some([a, b]) = plot.track {
                let side = (b - a).normalize().perp() * (2.9 / self.scale);
                self.drape(
                    land,
                    [a - side, a + side, b + side, b - side],
                    0.12,
                    0x86755d,
                );
            }
            let mut row = |along: f32, w: f32, h, colour| {
                let half = w / (plot.width * 2.);
                self.drape(land, plot.strip(along - half, along + half), h, colour);
            };
            let verge = verge_width(plot);
            row(verge * 0.5, plot.width * verge, 0.14, self.paint.pine[0]);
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
        patch(
            land,
            0.,
            1.,
            0.,
            1.,
            VERGE_LIFT,
            tint(ground, 0.87 + 0.1 * (seed % 4) as f32),
        );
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
                for n in 0..4 {
                    let p = at(0.18 + n as f32 * 0.2, 0.35 + 0.09 * (n % 2) as f32);
                    let h = (10. + ((seed + n) % 6) as f32) * u;
                    land.taper(
                        point(p, self.surface(p) - h * 0.6),
                        h * 1.45,
                        h * 0.31,
                        h * 1.29,
                        7,
                        [0x483d39, 0x604639, 0x39363a][n % 3],
                    );
                }
            } else {
                for n in 0..10 {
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
            patch(land, left, right, 0.06, 0.84, 0.14, mix(ground, hay, 0.68));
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

    fn windbreak(&self, land: &mut Batch, p: Vec2, height: f32, shade: usize) {
        let base = point(p, self.surface(p));
        let color = self.paint.pine[shade];
        if self.id == 3 {
            land.taper(base, height * 0.37, 0., height, 5, color);
            return;
        }
        let radius = (height * 0.57).min(7. / self.scale);
        let tip = base + Vec3::Y * height;
        // Smooth the normals across the five sides for distant rows.
        let side = mix(color, 0x657836, 0.24);
        let sun = tint(side, 1.54);
        for &[l, r] in CROWN.array_windows() {
            land.shaded_tri(
                [base + l * radius, base + r * radius, tip],
                [side, side, sun],
                [l, r, Vec3::Y],
            );
        }
    }

    /// A low hedge streamed with a field. The first edge runs along
    /// the row. Leave room for the gate and occasional gaps in the scrub.
    pub(super) fn hedge(
        &self,
        land: &mut Batch,
        mut bounds: [Vec2; 4],
        seed: usize,
        gate: Option<Vec2>,
    ) {
        let u = self.scale.recip();
        if (bounds[1] - bounds[0]).perp_dot(bounds[3] - bounds[0]) > 0. {
            bounds.reverse();
        }
        let [a, b, c, d] = bounds;
        let count = (a.distance(b) / (10. * u)).floor() as i32;
        let profile = |i| {
            let hash = woods::pattern(ivec2(seed as i32, i));
            let t = i as f32 / count as f32;
            let at = |x, h| {
                let p = a.lerp(b, t).lerp(d.lerp(c, t), x);
                point(p, self.surface(p) + h * u)
            };
            let top = at(
                0.34 + 0.26 * woods::byte(hash, 0),
                2.2 + woods::byte(hash, 1),
            );
            [
                at(0., 0.15),
                top,
                at(0.68 + 0.32 * woods::byte(hash, 2), 0.15),
            ]
        };
        let shade = self.paint.pine[0];
        for i in 1..count - 1 {
            let hash = woods::pattern(ivec2(i, seed as i32));
            if hash.is_multiple_of(7) {
                continue;
            }
            let [a, b, c] = profile(i);
            let [d, e, f] = profile(i + 1);
            if gate.is_some_and(|g| g.distance(b.midpoint(e).xz()) < 13. * u) {
                continue;
            }
            let crown = tint(self.paint.pine[1], 1. + woods::byte(hash, 3) * 0.52);
            land.gradient(a, d, e, b, shade, crown);
            land.gradient(b, e, f, c, crown, shade);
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
            self.hedge(
                &mut geo.land,
                plot.strip(0., verge_width(plot)),
                plot.index,
                plot.track.map(|[gate, _]| gate),
            );
            match plot.crop {
                Settlement::Orchard => {
                    plot.orchard(self.scale, |p, radius, size| {
                        let base = point(p, self.surface(p));
                        let shade = [0x475735, 0x5c663d, 0x455039, 0x665f31][size];
                        broadleaf(
                            &mut geo.land,
                            base,
                            radius * u,
                            (2. + 1.2 * radius) * u,
                            shade,
                        );
                    });
                }
                Settlement::Dairy => {
                    // Rail fences run along the edge of flat pastures.
                    for [a, b] in [
                        [plot.bounds[0], plot.bounds[3]],
                        [plot.bounds[1], plot.bounds[2]],
                    ] {
                        let count = (a.distance(b) * self.scale / 7.) as usize;
                        for i in 0..count {
                            let post = |j| {
                                let p = a.lerp(b, j as f32 / count as f32);
                                point(p, self.surface(p))
                            };
                            let v = post(i);
                            geo.land.taper(v, 0.19 * u, 0.16 * u, 1.7 * u, 3, 0x685240);
                            let q = post(i + 1);
                            let high = Vec3::Y * 1.35 * u;
                            let low = Vec3::Y * 1.1 * u;
                            geo.land
                                .quad(v + low, q + low, q + high, v + high, 0x91765c);
                            geo.land
                                .quad(q + low, v + low, v + high, q + high, 0x91765c);
                        }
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
                farms.reservations.push(Rect::from_center_size(
                    yard.centre,
                    vec2(117., 90.) * yard.scale,
                ));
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

const CROWN: [Vec3; 6] = [
    Vec3::X,
    Vec3::new(0.309017, 0., -0.9510565),
    Vec3::new(-0.809017, 0., -0.5877852),
    Vec3::new(-0.809017, 0., 0.5877852),
    Vec3::new(0.309017, 0., 0.9510565),
    Vec3::X,
];

// A closed, five-sided crown on a short trunk. The upper and lower
// faces share a ring so an orchard has no hidden horizontal caps.
pub(super) fn broadleaf(land: &mut Batch, base: Vec3, radius: f32, height: f32, shade: u32) {
    land.taper(base, 0.1 * radius, 0., height * 0.71, 3, 0x47362e);
    let tip = base + height * Vec3::Y;
    let fork = tip - 1.2 * radius * Vec3::Y;
    let ring = CROWN.map(|p| p + Vec3::Y * 0.42);
    let sun = tint(shade, 1.38);
    let shadow = tint(shade, 0.54);
    for &[l, r] in ring.array_windows() {
        let [a, b] = [l, r].map(|q| fork + radius * q);
        land.shaded_tri(
            [a, b, tip],
            [shade, shade, sun],
            [l.normalize(), r.normalize(), Vec3::Y],
        );
        land.colored_tri(b, a, fork, [shade, shade, shadow]);
    }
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
    fn streamed_hedges_face_up_and_leave_the_gate_clear_in_either_winding() {
        let board = Board::new(0);
        let mut strip =
            [vec2(0., 0.), vec2(0., 200.), vec2(8., 200.), vec2(8., 0.)].map(|p| p / board.scale);
        let gate = vec2(4., 100.) / board.scale;
        for _ in 0..2 {
            let mut land = Batch::default();
            board.hedge(&mut land, strip, 123, Some(gate));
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
    fn field_margins_have_low_hedges_between_surveyed_trees() {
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
                    && (2.1..3.5).contains(&((y - board.surface(p)) * board.scale))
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
    fn village_fields_reach_the_outskirts_of_the_built_core() {
        let b = Board::new(0);
        let mut g = Geometry::default();
        b.terraces(&mut g);
        for n in [1, 2, 4] {
            let centre = Vec2::from(b.map.buildings[n].pos);
            let inner = g
                .land
                .points
                .iter()
                .filter(|&&[x, _, z]| (vec2(x, z) * b.scale - centre).length() < 970.)
                .count();
            assert!(
                inner > 100,
                "village {n} has only {inner} inner field vertices"
            );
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
                            b.map.districts(b.id).farm_homes(i, b.farmyards(i)).len(),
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
                let (houses, fields) = farm_counts(map, id);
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
            let board = Board::new(map);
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
