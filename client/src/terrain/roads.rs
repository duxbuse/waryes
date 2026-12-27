//! Dimensions are metres. Only the distant route overlay uses a wider stroke.
use super::*;

pub(crate) use maps::{HIGHWAY_WIDTH as PAVEMENT, LOCAL_WIDTH as LOCAL_PAVEMENT};

// Quantise the map key to half-octaves so a scroll gesture needn't rebuild
// the markings at every frame. Street and neighbourhood views use real widths.
pub(super) fn chart_key(metres_per_pixel: f32) -> Option<u8> {
    (metres_per_pixel >= 8.).then(|| (metres_per_pixel.log2() * 2.).round() as u8)
}

fn ribbon([a, b]: [Vec2; 2], width: f32) -> [Vec2; 4] {
    let tangent = (b - a).normalize() * (width * 0.5);
    let side = tangent.perp();
    let (p, q) = (a - tangent, b + tangent);
    [p - side, p + side, q + side, q - side]
}

// The interpolated distance is a cheap broad phase. A half-percent grid
// can overestimate distance to a segment by up to half the cell diagonal.
pub(crate) fn near_lane(map: &Map, p: Vec2, local: bool, margin: f32) -> bool {
    let (segments, distance, width) = if local {
        (
            &map.secondary_roads,
            map.secondary_distance(p.into()),
            LOCAL_PAVEMENT,
        )
    } else {
        (&map.roads, map.road_distance(p.into()), PAVEMENT)
    };
    let radius = width * 0.5 + margin;
    distance <= map.size * 0.00354 + radius
        && segments.iter().any(|&line| {
            let [a, b] = line.map(Vec2::from);
            let v = b - a;
            let nearest = a + v * ((p - a).dot(v) / v.length_squared()).clamp(0., 1.);
            p.distance_squared(nearest) <= radius * radius
        })
}

#[derive(Clone, Copy, Default)]
struct Polygon {
    points: [Vec2; 8],
    n: usize,
}
impl Polygon {
    fn push(&mut self, p: Vec2) {
        self.points[self.n] = p;
        self.n += 1;
    }
    fn clip(&self, normal: Vec2, d: f32) -> Self {
        let mut out = Self::default();
        if self.n < 3 {
            return out;
        }
        let mut a = self.points[self.n - 1];
        let mut u = a.dot(normal) - d;
        for &b in &self.points[..self.n] {
            let v = b.dot(normal) - d;
            if (u < 0. && v > 0.) || (u > 0. && v < 0.) {
                out.push(a.lerp(b, u / (u - v)));
            }
            if v >= 0. {
                out.push(b);
            }
            a = b;
            u = v;
        }
        out
    }
}

impl Board {
    /// Conform the footprint to the same half-unit terrain triangles as
    /// the renderer. A single chord would float above a valley or bury a bend.
    pub(super) fn drape(
        &self,
        land: &mut Batch,
        corners: [Vec2; 4],
        height_metres: f32,
        color: u32,
    ) {
        let start = land.points.len();
        self.drape_surface(corners, height_metres, |[a, b, c]| land.tri(a, b, c, color));
        land.paving(start, self.id);
    }

    pub(super) fn drape_surface(
        &self,
        corners: [Vec2; 4],
        height_metres: f32,
        mut emit: impl FnMut([Vec3; 3]),
    ) {
        let mut face = Polygon::default();
        let mut min = corners[0];
        let mut max = min;
        for p in corners {
            face.push(p);
            min = min.min(p);
            max = max.max(p);
        }
        let [start, end] = [min, max].map(|p| (p * 2.).floor().as_ivec2());
        let at = |p| point(p, self.surface(p) + height_metres / self.scale);
        for x in start.x..=end.x {
            let u = x as f32 * 0.5;
            let column = face.clip(Vec2::X, u).clip(-Vec2::X, -u - 0.5);
            if column.n < 3 {
                continue;
            }
            for y in start.y..=end.y {
                let v = y as f32 * 0.5;
                let cell = column.clip(Vec2::Y, v).clip(-Vec2::Y, -v - 0.5);
                if cell.n < 3 {
                    continue;
                }
                for sign in [1., -1.] {
                    let half = cell.clip(vec2(sign, -sign), sign * (u - v));
                    if half.n < 3 {
                        continue;
                    }
                    let a = at(half.points[0]);
                    let mut b = at(half.points[1]);
                    for &c in &half.points[2..half.n] {
                        let c = at(c);
                        if (b - a).cross(c - a).y > 0. {
                            emit([a, b, c])
                        } else {
                            emit([a, c, b])
                        }
                        b = c;
                    }
                }
            }
        }
    }
    pub(super) fn road_cap(
        &self,
        land: &mut Batch,
        at: Vec2,
        radius: f32,
        height: f32,
        shade: u32,
    ) {
        let top = |p| point(p, self.surface(p) + height / self.scale);
        let ring = |i| {
            let angle = std::f32::consts::TAU * (i as f32 / 12.);
            top(at + vec2(angle.cos(), -angle.sin()) * (radius / self.scale))
        };
        let center = top(at);
        for i in 0..12 {
            land.tri(center, ring(i), ring(i + 1), shade);
        }
    }

    pub(super) fn roads(&self, geo: &mut Geometry) {
        for &road in &self.map.roads {
            let [a, b] = road.map(|p| Vec2::from(p) / self.scale);
            self.road_run(geo, a, b);
            for p in [a, b] {
                self.road_cap(&mut geo.land, p, PAVEMENT * 0.5, 0.47, 0x57595c);
            }
        }
        for &road in &self.map.secondary_roads {
            let lane = road.map(|p| Vec2::from(p) / self.scale);
            for (width, height, paint) in [
                (LOCAL_PAVEMENT + 4., 0.23, 0x887565),
                (LOCAL_PAVEMENT, 0.37, 0x504c4b),
                (0.35, 0.50, 0xc5ab77),
            ] {
                self.drape(
                    &mut geo.land,
                    ribbon(lane, width / self.scale),
                    height,
                    paint,
                );
            }
            for [start, end] in [road, [road[1], road[0]]] {
                if let Some(site) = self
                    .map
                    .buildings
                    .iter()
                    .find(|b| b.portals().contains(&start))
                {
                    self.arrival(geo, start.into(), end.into(), site.style);
                }
            }
        }
    }

    // The last stretch of a rural road changes character as it reaches
    // the town. Keep the verge clear wherever another lane merges into it.
    fn arrival(&self, geo: &mut Geometry, start: Vec2, end: Vec2, style: Style) {
        let delta = end - start;
        let dir = delta.normalize();
        let extent = delta.length() * 0.49;
        let industrial = matches!(style, Style::Foundry | Style::Tank);
        let spacing = if industrial { 48. } else { 72. };
        let u = self.scale.recip();
        for (n, side) in [1., -1., 1., -1.].into_iter().enumerate() {
            let distance = 32. + n as f32 * spacing;
            if distance > extent {
                break;
            }
            let at = start + dir * distance;
            self.road_light(geo, (at + dir.perp() * side * 11.) * u);
            if industrial {
                continue;
            }
            for (along, across) in [(-13., 23.), (3., 31.), (14., 19.)] {
                let p = at + dir * along - dir.perp() * across * side;
                if near_lane(self.map, p, true, 6.) || near_lane(self.map, p, false, 6.) {
                    continue;
                }
                let height = (12. + (across * 3. + n as f32) % 7.) * u;
                let base = point(p * u, self.surface(p * u));
                geo.land
                    .taper(base, 0.48 * u, 0.42 * u, height * 0.36, 4, 0x4e413c);
                geo.land.taper(
                    base + Vec3::Y * (height * 0.15),
                    height * 0.24,
                    0.,
                    height * 0.85,
                    5,
                    self.paint.pine[n % 2],
                );
            }
        }
    }

    fn road_light(&self, geo: &mut Geometry, v: Vec2) {
        if self.rail_intersects(Rect::from_center_size(v * self.scale, Vec2::ZERO), 1.) {
            return;
        }
        let u = self.scale.recip();
        let pos = v * self.scale;
        if near_lane(self.map, pos, true, 2.) || near_lane(self.map, pos, false, 2.) {
            return;
        }
        let base = point(v, self.surface(v));
        geo.land
            .taper(base - Vec3::Y * u, 0.65 * u, 0.32 * u, 10. * u, 4, 0x413b3a);
        geo.fire
            .block(base + Vec3::Y * 9. * u, vec3(1.9, 1., 1.9) * u, 0xffbb69);
    }

    pub(super) fn chart(&self, geo: &mut Geometry, key: u8) {
        let metre = self.scale.recip();
        let pixel = (0.5 * key as f32).exp2();
        self.rail_chart(geo, pixel);
        let street = (pixel * 1.2).clamp(13., 125.) * metre;
        chart_streets(self.map, |line| {
            self.drape(&mut geo.land, ribbon(line, street), 1.3, 0xc6b59d);
        });
        // Keep the highway casing above local streets at junctions.
        for (segments, ink, width, height) in [
            (
                &self.map.secondary_roads,
                0xd0c4ad,
                (pixel * 1.44).max(LOCAL_PAVEMENT),
                1.1,
            ),
            (&self.map.roads, 0xf7cb84, (pixel * 2.02).max(PAVEMENT), 1.8),
        ] {
            for &road in segments {
                let lane = road.map(|p| Vec2::from(p) * metre);
                let casing = width + pixel * 1.35;
                self.drape(
                    &mut geo.land,
                    ribbon(lane, casing * metre),
                    height,
                    0x292c37,
                );
                self.drape(
                    &mut geo.land,
                    ribbon(lane, width * metre),
                    height + 0.3,
                    ink,
                );
            }
        }
    }

    pub(super) fn road_run(&self, geo: &mut Geometry, a: Vec2, b: Vec2) {
        let u = self.scale.recip();
        let across = (b - a).normalize().perp() * u;
        let n = (a.distance(b) / 0.48).ceil() as usize;
        for i in 0..n {
            let p = a.lerp(b, i as f32 / n as f32);
            let q = a.lerp(b, (i + 1) as f32 / n as f32);
            let bridge = self.shore((p + q) * 0.5) < 0.05;
            let mut stripe = |offset: f32, width: f32, h, paint| {
                let l = across * (offset - width * 0.5);
                let r = across * (offset + width * 0.5);
                self.drape(&mut geo.land, [p + l, p + r, q + r, q + l], h, paint);
            };
            if bridge {
                // Retaining walls and parallel service strips break up the
                // broad crossing. The whole causeway remains passable.
                for side in [-1., 1.] {
                    for d in [65., 340., 715.] {
                        stripe(d * side, 11., 0.2, 0x414954);
                        stripe((d + 14.) * side, 3., 0.21, 0x998367);
                    }
                }
            }
            stripe(0., PAVEMENT + 5., 0.24, 0x917f6b);
            stripe(0., PAVEMENT, 0.4, if bridge { 0x555561 } else { 0x49494c });
            stripe(0., 0.65, 0.57, 0xc9a96b);
            for side in [-1., 1.] {
                stripe(side * 9.4, 0.45, 0.58, 0xbbb7aa);
            }
            // A pair of small lamps every few hundred metres, not a single
            // beacon on the scale of a whole interchange.
            if bridge || i % 3 == 0 {
                for side in [-1., 1.] {
                    self.road_light(geo, p + across * (side * 14.));
                }
            }
        }
    }
}

#[test]
fn the_road_chart_stays_clear_of_the_stave_dam_outlet() {
    let b = Board::new(1);
    let lake = b
        .map
        .reservoirs
        .iter()
        .find(|r| r.name == "Stave Dam")
        .unwrap();
    let outlet = (Vec2::from(lake.dam(b.scale)) + vec2(28., 206.)) / b.scale;
    let mut geo = Geometry::default();
    b.chart(&mut geo, chart_key(12.).unwrap());
    assert!(!geo.land.points.as_chunks::<3>().0.iter().any(|tri| {
        let [a, b, c] = tri.map(|p| Vec3::from(p).xz());
        [(a, b), (b, c), (c, a)]
            .iter()
            .all(|&(p, q)| (q - p).perp_dot(outlet - p) <= 0.)
    }));
}

#[test]
fn road_markings_hug_the_slopes_across_cell_boundaries() {
    let b = Board::new(0);
    let mut mesh = Batch::default();
    b.drape(
        &mut mesh,
        [
            vec2(-35.3, -41.),
            vec2(-35.27, -41.),
            vec2(-33., -39.),
            vec2(-33.03, -39.),
        ],
        0.42,
        0x888888,
    );
    assert!(mesh.points.len() > 40);
    for t in mesh.points.as_chunks::<3>().0 {
        let p = (Vec3::from(t[0]) + Vec3::from(t[1]) + Vec3::from(t[2])) / 3.;
        assert!(((p.y - b.surface(p.xz())) * b.scale - 0.42).abs() < 0.05);
    }
}

#[test]
fn road_pavement_meets_the_street_at_every_connected_portal() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut geo = Geometry::default();
        b.roads(&mut geo);
        for site in &b.map.buildings {
            for gate in site.portals() {
                if !b
                    .map
                    .secondary_roads
                    .iter()
                    .any(|road| road.contains(&gate))
                {
                    continue;
                }
                let p = Vec2::from(gate) / b.scale;
                let paved = geo.land.points.as_chunks::<3>().0.iter().any(|tri| {
                    let [a, b, c] = tri.map(|v| Vec3::from(v).xz());
                    [(a, b), (b, c), (c, a)]
                        .iter()
                        .all(|&(l, r)| (r - l).perp_dot(p - l) <= 1e-7)
                });
                assert!(paved, "{} at {gate:?} in {}", site.name, b.map.name);
            }
        }
    }
}

#[test]
fn arriving_at_a_district_has_lit_verges_and_clear_pavement() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut geo = Geometry::default();
        b.roads(&mut geo);
        for site in &b.map.buildings {
            assert!(
                site.portals().iter().any(|&entrance| {
                    geo.fire.points.iter().any(|&[x, _, z]| {
                        (vec2(x, z) * b.scale).distance(Vec2::from(entrance)) < 160.
                    })
                }),
                "unlit approaches {} {:?}",
                b.map.name,
                site.pos
            );
        }
        for &[x, _, z] in &geo.fire.points {
            let p = vec2(x, z) * b.scale;
            assert!(
                !near_lane(b.map, p, true, 0.) && !near_lane(b.map, p, false, 0.),
                "{} lamp over a carriageway at {p}",
                b.map.name
            );
        }
    }
}
