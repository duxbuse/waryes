//! Municipal storage basins. Coordinates are hundredths of map width.
//! Only the atlas defines them. Scaled prototypes can leave them out.
use super::*;
use glam::Vec2;

#[derive(Debug)]
enum Catchment {
    Fork,
    Broad,
    Inlet,
    Bend,
}
use Catchment::*;

#[derive(Debug)]
pub struct Reservoir {
    pub name: &'static str,
    pos: Point,
    /// Metropolitan basins serve at least one city and have two intake towers.
    pub metropolitan: bool,
    south: bool,
    profile: Catchment,
}

impl Reservoir {
    pub fn centre(&self, scale: f32) -> Point {
        self.pos.map(|v| v * scale)
    }

    /// Match the half-percent shore samples used by map picking.
    pub fn contains(&self, p: Point, scale: f32) -> bool {
        let [x, z] = p.map(|v| v / scale);
        if (self.pos[0] - x).abs().max((self.pos[1] - z).abs()) > 2.5 {
            return false;
        }
        let [a, b] = [x, z].map(|v| (v * 2.).floor() * 0.5);
        let row = |y| {
            let l = self.distance([a, y]);
            l + (self.distance([a + 0.5, y]) - l) * 2. * (x - a)
        };
        let top = row(b);
        top + (row(b + 0.5) - top) * 2. * (z - b) < 0.
    }

    /// Centreline of the flat spillway at the low end of the basin.
    pub fn dam(&self, scale: f32) -> Point {
        let [x, z] = self.pos;
        [x * scale, (z + self.direction() * self.depth()) * scale]
    }

    fn direction(&self) -> f32 {
        if self.south { 1. } else { -1. }
    }

    fn depth(&self) -> f32 {
        if self.metropolitan { 0.82 } else { 0.53 }
    }

    // A broad forebay and two unequal, branching headwaters.
    fn distance(&self, [x, z]: Point) -> f32 {
        let dx = x - self.pos[0];
        let dz = (z - self.pos[1]) * self.direction();
        let reach = dx.abs().max(dz.abs());
        if reach > 10. {
            return reach - 2.;
        }
        let d = self.depth();
        let side = if self.pos[0] > 0. { 1. } else { -1. };
        let p = [dx * side / d, dz / d];
        let inlet = |to, width| offset(p, [[0., 0.], to]) - width;
        let bank = length(p, [0., 0.]) - 1.35;
        let valley = match self.profile {
            Fork => bank
                .min(inlet([-0.93, -1.43], 0.70))
                .min(inlet([1.15, -0.90], 0.56)),
            Inlet => bank.min(inlet([-0.87, -1.33], 0.62)),
            Bend => bank.min(inlet([1.07, -0.88], 0.56)),
            Broad => bank,
        };
        valley.max(p[1] - 1.) * d
    }
}

impl Map {
    pub(super) fn plan_water_lanes(&self) -> Vec<[Vec2; 3]> {
        self.reservoirs
            .iter()
            .map(|lake| self.plant_lane(lake))
            .collect()
    }

    pub fn plant_lanes(&self) -> &[[Vec2; 3]] {
        &self.plant_lanes
    }
    // Match the service court to a road shoulder. Try the nearest point on
    // each road first, allowing a lateral bend around the lake if needed.
    fn plant_lane(&self, lake: &Reservoir) -> [Vec2; 3] {
        let dam = Vec2::from(lake.dam(self.size / 100.));
        let forward = (dam - Vec2::from(lake.centre(self.size / 100.))).normalize();
        let gate = dam + forward * 192.;
        let mut options = Vec::new();
        for &edge in self.roads.iter().chain(&self.secondary_roads) {
            let [a, b] = edge.map(Vec2::from);
            let dir = (b - a).normalize();
            let along = (gate - a).dot(dir).clamp(0., a.distance(b));
            for offset in [0., -650., 650., -1600., 1600.] {
                let p = a + dir * (along + offset).clamp(0., a.distance(b));
                if p.distance(gate) > 14000. {
                    continue;
                }
                for side in [0., -520., 520., -1480., 1480.] {
                    let turn = gate + forward * 84. + Vec2::X * side;
                    if (p - turn).dot(turn - gate)
                        < -0.45 * (turn - gate).length() * p.distance(turn)
                    {
                        continue;
                    }
                    options.push((gate.distance(turn) + turn.distance(p), [gate, turn, p]));
                }
            }
        }
        options.sort_by(|a, b| a.0.total_cmp(&b.0));
        options
            .into_iter()
            .map(|(_, lane)| lane)
            .find(|lane| {
                lane.array_windows::<2>()
                    .all(|&[a, b]| self.lane_clear(a, b))
            })
            .unwrap_or_else(|| panic!("no dry access to {}", lake.name))
    }

    fn lane_clear(&self, a: Vec2, b: Vec2) -> bool {
        let rail = self
            .railway
            .intersects(a.midpoint(b), (b - a).abs() * 0.5, 12.);
        let steps = (a.distance(b) / 20.).ceil().max(1.) as usize;
        (0..=steps).all(|n| {
            let p = a.lerp(b, n as f32 / steps as f32);
            self.park_at(p.into()).is_none()
                && self.shore(p.into()) > 30.
                && (!rail || !self.railway.intersects(p, Vec2::splat(14.), 0.))
                && !self.buildings.iter().any(|v| {
                    (Vec2::from(v.pos) - p)
                        .abs()
                        .cmple(Vec2::from(v.size) * 0.5 + Vec2::splat(26.))
                        .all()
                })
        })
    }
    pub fn water_lane_intersects(&self, p: Vec2, half_size: Vec2) -> bool {
        let half = half_size + Vec2::splat(12.);
        self.plant_lanes().iter().any(|lane| {
            lane.array_windows::<2>().any(|&[a, b]| {
                let n = (b - a).perp();
                a.min(b).cmple(p + half).all()
                    && a.max(b).cmpge(p - half).all()
                    && n.dot(p - a).abs() <= n.abs().dot(half)
            })
        })
    }

    /// Identify each town's closest municipal supply on the fixed atlas.
    pub fn supply(&self, building: usize) -> &Reservoir {
        let pos = self.buildings[building].pos;
        let d = |r: &Reservoir| length(pos, r.centre(self.size / 100.));
        self.reservoirs
            .iter()
            .min_by(|a, b| d(a).total_cmp(&d(b)))
            .expect("every battlefield has municipal reservoirs")
    }
}

pub(super) fn shore(reserves: &[Reservoir], p: Point, scale: f32) -> f32 {
    let q = p.map(|v| v / scale);
    reserves
        .iter()
        .map(|r| r.distance(q))
        .fold(f32::INFINITY, f32::min)
        * scale
}

const fn basin(
    name: &'static str,
    x: i16,
    z: i16,
    metropolitan: bool,
    south: bool,
    profile: Catchment,
) -> Reservoir {
    Reservoir {
        name,
        pos: [x as f32, z as f32],
        metropolitan,
        south,
        profile,
    }
}

pub(super) fn reservoirs(map_index: usize) -> &'static [Reservoir] {
    const LAKES: [&[Reservoir]; COUNT] = [
        // Black Isle
        &[
            basin("Ferry Mere", -26, 1, true, true, Fork),
            basin("King's Tarn", 26, -1, true, false, Broad),
            basin("Coldbeck", -26, -27, false, true, Bend),
            basin("East Burn", 25, 28, false, false, Inlet),
            basin("Foxwood", 32, -23, false, false, Fork),
            basin("Old Plough", -32, 23, false, true, Inlet),
            basin("Upper Weir", 3, -17, false, false, Broad),
            basin("South Weir", -2, 17, false, true, Bend),
        ],
        // Cinder Ward
        &[
            basin("Glazier", -26, -32, true, false, Fork),
            basin("Calder Lake", 34, 34, true, false, Broad),
            basin("Stave Dam", -28, 4, true, true, Bend),
            basin("Thread Dam", 28, -4, true, false, Inlet),
            basin("Bourse Pool", 5, -9, true, true, Fork),
            basin("South Lock", -6, 30, false, true, Inlet),
            basin("Tidewater", -26, 41, true, false, Broad),
            basin("Wool Mill", 26, -30, false, true, Bend),
        ],
        // Iron Basin
        &[
            basin("Rustwater", -36, -5, true, true, Fork),
            basin("Ore Lake", 37, 3, true, false, Broad),
            basin("Blackwater", -12, -7, true, false, Bend),
            basin("Forge Lake", 12, 7, true, true, Inlet),
            basin("Crag Tarn", -25, -34, false, true, Fork),
            basin("Basalt Dam", 25, 34, false, false, Inlet),
            basin("North Pit", -4, -25, false, false, Broad),
            basin("South Pit", 4, 25, false, true, Bend),
            basin("Milk Run", 40, -21, false, false, Fork),
            basin("White Lake", -40, 21, false, true, Broad),
        ],
        // Bleak Sound
        &[
            basin("Rime Lake", -24, 6, true, true, Bend),
            basin("Sound Dam", 24, 6, true, false, Inlet),
            basin("Snow Lake", -41, -20, false, true, Fork),
            basin("Heron Lake", 41, -20, false, false, Inlet),
            basin("Gull Water", -30, 33, false, true, Broad),
            basin("Blue Fold", 30, 33, false, false, Bend),
            basin("Icemelt", -9, -26, false, true, Fork),
            basin("Cliff Tarn", 2, -27, false, false, Broad),
        ],
        // The Crown
        &[
            basin("Crow Lake", -41, 10, true, true, Bend),
            basin("Hammer Lake", 41, -10, true, false, Inlet),
            basin("Regent Mere", -13, 11, true, true, Fork),
            basin("Royal Mere", 13, -11, true, false, Inlet),
            basin("Vigil Lake", -42, -28, false, true, Broad),
            basin("Altar Dam", 42, 28, false, false, Bend),
            basin("Watch Dam", -14, 23, false, false, Fork),
            basin("Vault Dam", 14, -23, false, true, Broad),
            basin("Jewel Tarn", 2, -29, false, false, Bend),
            basin("Bell Tarn", -2, 29, false, true, Inlet),
            basin("West Pool", -15, -10, false, false, Fork),
            basin("East Pool", 17, 7, false, true, Inlet),
        ],
    ];
    LAKES[map_index]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_district_has_a_reserve_of_real_water_nearby() {
        for map in (0..COUNT).map(get) {
            assert!(
                !map.reservoirs.is_empty(),
                "no municipal supply on {}",
                map.name
            );
            let scale = map.size / 100.;
            for (i, b) in map.buildings.iter().enumerate() {
                let r = map.supply(i);
                let p = r.centre(scale);
                assert!(!map.walkable(p));
                assert!(
                    length(b.pos, p) < 21_000.,
                    "{} too far from {}",
                    b.name,
                    r.name
                );
                assert!(!b.settlement.is_city() || r.metropolitan);
            }
            for r in map.reservoirs {
                let customers =
                    (0..map.buildings.len()).filter(|&i| std::ptr::eq(map.supply(i), r));
                assert_eq!(
                    customers
                        .clone()
                        .any(|i| map.buildings[i].settlement.is_city()),
                    r.metropolitan,
                    "{}",
                    r.name
                );
                assert!(customers.count() > 0);
            }
            println!(
                "{} | {} reservoirs supplying {} settlements",
                map.name,
                map.reservoirs.len(),
                map.buildings.len()
            );
        }
    }

    #[test]
    fn reservoirs_leave_highways_and_local_roads_dry() {
        for map in (0..COUNT).map(get) {
            let scale = map.size / 100.;
            for (roads, margin) in [(&map.roads, ROAD_RADIUS), (&map.secondary_roads, 0.1)] {
                for &edge in roads {
                    let steps = (length(edge[0], edge[1]) / (scale * 0.1)).ceil() as usize;
                    for i in 0..=steps {
                        let p = interpolate(edge[0], edge[1], i as f32 / steps as f32);
                        assert!(
                            shore(map.reservoirs, p, scale) > margin * scale,
                            "{} at {p:?}",
                            map.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn sampled_shorelines_show_distinct_catchments_without_cutting_another_waterway() {
    for map in (0..COUNT).map(get) {
        let scale = map.size / 100.;
        let mut profiles = std::collections::BTreeSet::new();
        for r in map.reservoirs {
            let mut profile = Vec::new();
            for i in -10..=10 {
                for j in -10..=10 {
                    let point = [
                        (r.pos[0] + i as f32 * 0.2) * scale,
                        (r.pos[1] + j as f32 * 0.2) * scale,
                    ];
                    let wet = r.contains(point, scale);
                    assert_eq!(wet, !map.ground(point), "{} at {point:?}", r.name);
                    if wet {
                        profile.push((i, j));
                    }
                }
            }
            profiles.insert(profile.len());
        }
        assert!(
            profiles.len() >= 4,
            "{} has repeated catchments {profiles:?}",
            map.name
        );
    }
}
