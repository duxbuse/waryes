//! Dimensions are metres. Only the distant route overlay uses a wider stroke.
mod copses;
use super::*;
mod crossings;
mod embankment;
mod shoulders;
mod verges;
pub(super) use verges::Mill;

pub(crate) use maps::{HIGHWAY_WIDTH as PAVEMENT, LOCAL_WIDTH as LOCAL_PAVEMENT};

/// Nearest point on a road centreline, in playable metres. The draped
/// driveway can safely extend under the full width of the road surface.
pub(super) fn connection(map: &Map, p: Vec2) -> Vec2 {
    map.roads
        .iter()
        .chain(&map.secondary_roads)
        .map(|line| {
            let [a, b] = line.map(|x| Vec2::from(x) * (maps::PLAYABLE_SIZE as f32 / map.size));
            project(p, a, b)
        })
        .min_by(|a, b| p.distance_squared(*a).total_cmp(&p.distance_squared(*b)))
        .expect("a battlefield has approach roads")
}

pub(super) fn project(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let d = b - a;
    a + d * ((p - a).dot(d) / d.length_squared().max(f32::EPSILON)).clamp(0., 1.)
}

// The scenery atlas is larger than the match. The highway and its
// bridge use the same playable width on both sides of that conversion.
fn highway_width(map: &Map) -> f32 {
    PAVEMENT * (map.size / maps::PLAYABLE_SIZE as f32)
}

// Quantise the map key to half-octaves so a scroll gesture needn't rebuild
// the markings at every frame. Street and neighbourhood views use real widths.
pub(super) fn chart_key(metres_per_pixel: f32) -> Option<u8> {
    (metres_per_pixel >= 8.).then(|| (metres_per_pixel.log2() * 2.).round() as u8)
}

// Reduce the secondary grid before the runway or central boulevards
// lose contrast. Over snow retain a darker rim on the minor roads.
fn chart_detail(id: usize, pixel: f32) -> (f32, f32) {
    let dense = matches!(id, maps::airfield::BOARD | 4);
    let far = blend((pixel - 8.) / 24.);
    let local = if dense {
        blend((pixel - 8.) / 17.)
    } else {
        far * 0.55
    };
    let edge = if id == 3 {
        1.35 + far * 0.81
    } else {
        1.35 - local * if dense { 0.84 } else { 0.62 }
    };
    (local, edge)
}

fn airport_link(delta: Vec2, ink: u32, width: f32, fade: f32) -> (u32, f32) {
    if delta.x.abs() >= delta.y.abs() || fade <= 0. {
        return (ink, width);
    }
    (mix(ink, 0x837967, 0.78 * fade), width * (1. - 0.32 * fade))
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
        (&map.roads, map.road_distance(p.into()), highway_width(map))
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
            self.bend_caps(
                &mut geo.land,
                [a, b],
                highway_width(self.map),
                0.39,
                0x49494c,
            );
        }
        for &road in &self.map.secondary_roads {
            let lane = road.map(|p| Vec2::from(p) / self.scale);
            let [a, b] = lane;
            let n = (b - a).normalize().perp() * (0.5 * LOCAL_PAVEMENT / self.scale);
            self.shoulders(&mut geo.land, lane, LOCAL_PAVEMENT);
            self.drape(&mut geo.land, [a - n, a + n, b + n, b - n], 0.37, 0x504c4b);
            self.bend_caps(&mut geo.land, lane, LOCAL_PAVEMENT, 0.36, 0x504c4b);
            self.lane_paint(&mut geo.land, lane, LOCAL_PAVEMENT);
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
        // At theatre scale a tight circuit of local streets can read as
        // a second zone border. Subdue it most in the two gridded cities.
        let dense = matches!(self.id, maps::airfield::BOARD | 4);
        let far = blend((pixel - 8.) / 24.);
        let quiet = far * if dense { 1. } else { 0.55 };
        // The overlay's secondary roads sit behind the zone perimeter.
        // Retain the casing and colour contrast on the through routes.
        let (local, edge) = chart_detail(self.id, pixel);
        let circuit = if dense { far } else { 0. };
        let street = (pixel * (1.2 - 0.35 * local)).clamp(13., 125.) * metre;
        chart_streets(self.map, |line| {
            self.drape(
                &mut geo.land,
                ribbon(line, street),
                1.3,
                mix(0xc6b59d, 0x82796e, local),
            );
        });
        // Keep the highway casing above local streets at junctions.
        for (segments, ink, width, border, height) in [
            (
                &self.map.secondary_roads,
                mix(0xd0c4ad, 0x928b7d, local),
                (pixel * (1.44 - local * 0.37 - circuit * 0.15)).max(LOCAL_PAVEMENT),
                edge,
                1.1,
            ),
            (
                &self.map.roads,
                mix(0xfad493, 0xe5bd8a, quiet),
                (pixel * (2.14 - 0.16 * circuit)).max(highway_width(self.map)),
                1.66,
                1.8,
            ),
        ] {
            for &road in segments {
                let lane = road.map(|p| Vec2::from(p) * metre);
                // Distinguish Cinder’s continuous east-west highways from
                // the loops that feed the hangars and the cathedral ring.
                let [a, b] = lane.map(|p| p * water::METRES);
                let (ink, width) = if self.id == maps::airfield::BOARD {
                    airport_link(b - a, ink, width, local)
                } else {
                    (ink, width)
                };
                let casing = width + pixel * border;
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
        let pitch = pixel * water::METRES * metre;
        match self.id {
            0 => self.crossing_chart(&mut geo.land, pitch),
            maps::airfield::BOARD => {
                self.flight_chart(&mut geo.land, pitch);
                self.bridge_chart(&mut geo.land, pixel * metre);
            }
            3 => self.bridge_chart(&mut geo.land, pixel * metre),
            4 => self.capital_chart(&mut geo.land, pitch),
            _ => (),
        }
    }

    // The airport canals and the fjord carry both trains and trucks.
    // Trace just the highway decks across the actual banks, so that the
    // solid road and the broken rail stay distinct through fog.
    fn bridge_chart(&self, land: &mut Batch, pixel: f32) {
        if self.id == 3 && pixel * water::METRES >= 6. {
            sound_berths(land, pixel * water::METRES);
        }
        for &road in &self.map.roads {
            let [a, b] = road.map(|p| Vec2::from(p) / self.scale);
            let steps = (a.distance(b) / 0.12).ceil() as usize;
            let mut start = None;
            for i in 0..=steps {
                let p = a.lerp(b, i as f32 / steps as f32);
                if i < steps && self.shore(p) <= 0. {
                    start.get_or_insert(p);
                } else if let Some(bank) = start.take()
                    && p.distance_squared(bank) > 0.16
                {
                    for (w, h, ink) in [(4.85, 2.4, 0x222732), (2.8, 2.65, 0xffdda2)] {
                        self.drape(land, ribbon([bank, p], w * pixel), h, ink);
                    }
                }
            }
        }
    }

    pub(super) fn road_run(&self, geo: &mut Geometry, a: Vec2, b: Vec2) {
        self.shoulders(&mut geo.land, [a, b], highway_width(self.map));
        self.lane_paint(&mut geo.land, [a, b], highway_width(self.map));
        let across = (b - a).normalize().perp() / water::METRES;
        let n = (a.distance(b) / 0.48).ceil() as usize;
        for i in 0..n {
            let p = a.lerp(b, i as f32 / n as f32);
            let q = a.lerp(b, (i + 1) as f32 / n as f32);
            let bridge = self.shore((p + q) * 0.5) < 0.05;
            self.embankment(&mut geo.land, p, q);
            let side = across * (PAVEMENT * 0.5);
            self.drape(
                &mut geo.land,
                [p - side, p + side, q + side, q - side],
                0.4,
                if bridge { 0x555561 } else { 0x49494c },
            );
            // A pair of small lamps every few hundred metres, not a single
            // beacon on the scale of a whole interchange.
            if bridge || i % 3 == 0 {
                for side in [-1., 1.] {
                    self.road_light(geo, p + across * (side * 12.6));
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

#[test]
fn causeway_paving_always_has_ground_beneath_it() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut geo = Geometry::default();
        for &road in &board.map.roads {
            let [a, b] = road.map(|p| Vec2::from(p) / board.scale);
            board.road_run(&mut geo, a, b);
        }
        for &[x, _, z] in &geo.land.points {
            let p = vec2(x, z);
            assert!(
                board.map.ground(board.pos(p)),
                "{} has a floating road detail at {p}",
                board.map.name
            );
        }
    }
}

#[test]
fn paint_stops_before_the_iron_basin_junction() {
    let b = Board::new(2);
    let mut geo = Geometry::default();
    b.roads(&mut geo);
    // The diagonal leaves both depots from their offset street portals.
    // Their midpoint is not the atlas origin.
    let gate = |name: &str, side: usize| {
        let town = b
            .map
            .buildings
            .iter()
            .find(|town| town.name == name)
            .unwrap();
        Vec2::from(town.portals()[side]) / b.scale
    };
    let west = gate("Low Siding", 1);
    let east = gate("Fuel Point", 0);
    let junction = west.lerp(east, west.y / (west.y - east.y));
    let mut paved = false;
    for tri in geo.land.points.as_chunks::<3>().0 {
        let [a, c, d] = tri.map(|p| Vec3::from(p).xz());
        if [(a, c), (c, d), (d, a)]
            .iter()
            .all(|&(p, q)| (q - p).perp_dot(junction - p) <= 0.)
        {
            let lift = (tri[0][1] - b.surface(a)) * b.scale;
            assert!(lift < 0.49, "paint passes through the junction at {lift} m");
            paved |= lift >= 0.39;
        }
    }
    assert!(paved);
}

#[test]
fn highway_shoulders_blend_gravel_into_ground_on_both_sides() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut geo = Geometry::default();
        board.road_run(&mut geo, vec2(-34., -23.), vec2(-33., -23.));
        for sign in [-1., 1.] {
            assert!(
                geo.land
                    .points
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .zip(geo.land.colors.as_chunks::<3>().0)
                    .any(|(tri, colour)| {
                        tri.iter()
                            .all(|v| (v[2] + 23.) * water::METRES * sign >= PAVEMENT * 0.5 - 0.2)
                            && (colour[0] != colour[1] || colour[1] != colour[2])
                    }),
                "flat shoulder on {} side {sign}",
                board.map.name
            );
        }
    }
}

#[test]
fn crossing_deck_stays_close_to_the_highway_width() {
    let board = Board::new(0);
    let mut geo = Geometry::default();
    board.road_run(&mut geo, vec2(-15., 0.), vec2(-6., 0.));
    let max_half = geo
        .land
        .points
        .iter()
        .map(|p| p[2].abs() * water::METRES)
        .fold(0., f32::max);
    assert!(
        (13.9..=14.01).contains(&max_half),
        "deck half-width {max_half} m"
    );
}

#[test]
fn full_map_casing_keeps_both_dry_dock_and_fjord_crossings_visible() {
    for (id, decks) in [
        (1, [vec2(-8., 40.), vec2(8., 40.)]),
        (3, [vec2(0., -4.), vec2(0., 18.)]),
    ] {
        let b = Board::new(id);
        let mut geo = Geometry::default();
        b.chart(&mut geo, chart_key(42.).unwrap());
        for deck in decks {
            let coverage = geo
                .land
                .points
                .iter()
                .filter(|&&[x, y, z]| {
                    let p = vec2(x, z);
                    (p.x - deck.x).abs() < 2.7
                        && (p.y - deck.y).abs() < 0.38
                        && (y - b.surface(p)) * b.scale > 2.32
                })
                .count();
            assert!(
                coverage > 10,
                "{} deck at {deck} disappears into the route overlay ({coverage})",
                b.map.name
            );
        }
    }
}

// Follow the timber approaches and transverse quays in wharves::draw.
// At full extent give the edges a dark casing and keep the head of each
// berth 95 m clear of the road axis. The decks are level over open water.
fn sound_berths(land: &mut Batch, pixel: f32) {
    let rim = pixel.clamp(7., 20.) * 0.84;
    for (x, z, reach) in [
        (-850_f32, -1000., 146.),
        (1110., -1000., 146.),
        (-1550., 3800., 190.),
        (1720., 3400., 190.),
    ] {
        let cargo = z > 0.;
        let plank = if cargo { 0xb9834f } else { 0x8fb7bc };
        let edge = 0x222e38;
        let side = -x.signum();
        let mut deck = |d: f32, w: f32, length: f32, h: f32, ink| {
            let at = |a: f32, b: f32| {
                vec3(x + side * (d + a * w), h, z + side * b * length) / water::METRES
            };
            land.quad(
                at(-0.5, -0.5),
                at(-0.5, 0.5),
                at(0.5, 0.5),
                at(0.5, -0.5),
                ink,
            );
        };
        // Leave the original dimensions inside the inked outline.
        let head = reach + 30.;
        deck(reach * 0.5, reach, 48. + 2. * rim, 7., edge);
        deck(reach * 0.5, reach, 48., 7.25, plank);
        deck(head, 60. + 2. * rim, 210., 7.5, edge);
        deck(
            head,
            60.,
            210. - rim,
            7.75,
            if cargo { 0xf6bf75 } else { 0xd4edef },
        );
        if cargo {
            // Foreshorten the orange loading beam across the timber deck.
            deck(head + 4., 116., 46., 8., edge);
            deck(head + 4., 104., 29., 8.25, 0xe19138);
        } else {
            // The ferry’s pale cabin runs parallel to the transverse quay.
            deck(reach + 87., 42., 138., 8., edge);
            deck(reach + 87., 28., 91., 8.25, 0xe2eee9);
        }
    }
}

#[test]
fn sound_chart_marks_real_terminal_heads_without_extending_the_crossings() {
    let board = Board::new(3);
    let mut scene = Geometry::default();
    wharves::draw(&board, &mut scene);
    let mut chart = Batch::default();
    board.bridge_chart(&mut chart, 20. / water::METRES);
    for tip in [vec2(-674., -1000.), vec2(-1330., 3800.)] {
        for end in [-1., 1.] {
            let corner = tip + Vec2::Y * end * 105.;
            for mesh in [&scene.land, &chart] {
                assert!(
                    mesh.points
                        .iter()
                        .any(|&[x, _, z]| (vec2(x, z) * water::METRES).distance(corner) < 35.),
                    "missing berth at {corner}"
                );
            }
        }
        assert!(
            chart
                .points
                .iter()
                .all(|&[x, _, z]| (z * water::METRES - tip.y).abs() > 115.
                    || (x * water::METRES).abs() > tip.x.abs() - 80.),
            "false crossing at {tip}"
        );
    }
}

#[test]
fn glacier_routes_have_stronger_casing_than_the_airport_service_grid() {
    let (grid, edge) = chart_detail(maps::airfield::BOARD, 22.63);
    let (snow, rim) = chart_detail(3, 22.63);
    assert!(grid > 0.82 && snow < 0.42);
    assert!(rim >= 1.8 && rim > edge * 2.);
}

#[test]
fn service_grid_at_the_airfield_cannot_outweigh_the_east_west_routes() {
    let ink = 0xfad493;
    let through = airport_link(Vec2::X, ink, 24., 1.);
    let cross = airport_link(Vec2::Y, ink, 24., 1.);
    assert_eq!(through, (ink, 24.));
    assert!(cross.1 <= 18. && cross.0 != ink);
    assert_eq!(airport_link(Vec2::Y, ink, 24., 0.), through);
}
