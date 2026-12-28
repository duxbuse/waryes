//! River, lake and reservoir banks. Coordinates are hundredths of map width.
//! Only the atlas defines them. Scaled prototypes can leave them out.
use super::noise::noise;
use super::*;
use glam::{Vec2, vec2};

// Work in atlas units so scenery, movement and the minimap see the same
// coves. Rotate between scales to keep the contours off the grid axes.
fn eroded_bank(p: Vec2) -> f32 {
    let q = vec2(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
    noise(p * 0.25) * 0.94
        + noise(q * 0.72) * 0.38
        + noise(p * 1.7) * 0.14
        + noise(q * 4.2) * 0.065
        + noise(p * 9.1) * 0.032
}

// Narrow spurs run out into the closed lakes from their surrounding
// ridges. Pair them by half-turn like the two lake districts in the atlas.
fn headlands(index: usize, [x, z]: Point, distance: f32) -> f32 {
    let spurs: &[(Point, Point, f32)] = match index {
        2 => &[
            ([-13., -18.], [-10.7, -16.6], 1.72),
            ([-4., -22.], [-2.7, -17.55], 1.38),
            ([0., -7.], [2.3, -8.6], 1.85),
            ([10., -10.], [8.5, -12.45], 0.82),
            ([6., -24.], [7.25, -22.9], 1.02),
        ],
        4 => &[
            ([-25., -27.], [-21., -29.], 0.92),
            ([-18., -34.], [-16., -29.], 1.),
            ([-13., -21.], [-11., -23.], 0.67),
            ([17., -18.], [21.1, -16.4], 1.28),
            ([24., -12.], [22., -13.5], 0.97),
            ([17., -9.], [18.6, -10.3], 0.66),
        ],
        _ => return distance,
    };
    let p = if z < 0. { [x, z] } else { [-x, -z] };
    spurs.iter().fold(distance, |d, &(a, b, r)| {
        let q = project(p, [a, b]);
        let radius = r * (0.45 + length(q, b) / length(a, b));
        // A smooth union rounds the root where the spur joins the bank.
        let spur = radius - length(p, q);
        let overlap = (1. - (d - spur).abs() / 1.6).max(0.);
        d.max(spur) + 0.4 * overlap * overlap
    })
}

pub(super) fn channel(index: usize, p: Point, distance: f32) -> f32 {
    if distance >= 2.5 {
        return distance;
    }
    let distance = headlands(index, p, distance);
    let strength = match index {
        1 => 0.47, // Narrow industrial canals
        3 => 1.12, // Broken fjord coast
        _ => 1.,
    };
    let relief = eroded_bank(Vec2::from(p) + vec2(13.7, -21.3) * index as f32);
    // Let headlands project farther into a channel than the inlets cut
    // into the surrounding settlements. Fade back to the deep channel.
    let offset = if relief < 0. { relief * 0.44 } else { relief };
    distance + strength * offset * smooth((2.5 + distance) / 1.7) * smooth((1.5 - distance) / 1.1)
}

/// A 100 m terrain cell spans eight 12.5 m bank intervals at playable scale.
pub const BANK_STEPS: usize = 8;

#[derive(Debug)]
pub(super) struct Bank {
    samples: [[f32; BANK_STEPS + 1]; BANK_STEPS + 1],
    pub(super) mixed: bool,
}

impl Bank {
    pub(super) fn corners(&self, x: usize, z: usize) -> [f32; 4] {
        let rows = &self.samples;
        [
            rows[z][x],
            rows[z][x + 1],
            rows[z + 1][x],
            rows[z + 1][x + 1],
        ]
    }

    pub(super) fn value(&self, uv: Point) -> f32 {
        let [u, v] = uv.map(|v| v * BANK_STEPS as f32);
        let [x, z] = [u, v].map(|v| (v as usize).min(BANK_STEPS - 1));
        bilinear(self.corners(x, z), u - x as f32, v - z as f32)
    }
}

fn bilinear([a, b, c, d]: [f32; 4], u: f32, v: f32) -> f32 {
    let top = a + (b - a) * u;
    top + (c + (d - c) * u - top) * v
}

impl Map {
    /// Only refine the narrow strip around the shore. Blend back to the
    /// coarse field at the strip boundary so depth and bank colours join.
    pub(super) fn bake_banks(&self, shore: impl Fn(Point) -> f32) -> Vec<Option<Box<Bank>>> {
        let scale = self.size / 100.;
        let mut banks = Vec::with_capacity(self.samples.len());
        for k in 0..self.samples.len() {
            let (i, j) = (k % SIDE, k / SIDE);
            if i == SIDE - 1 || j == SIDE - 1 {
                banks.push(None);
                continue;
            }
            let coarse = [k, k + 1, k + SIDE, k + SIDE + 1].map(|i| self.samples[i].shore / scale);
            if coarse.iter().all(|&d| d > 0.9) || coarse.iter().all(|&d| d < -0.9) {
                banks.push(None);
                continue;
            }
            let mut wet = false;
            let mut dry = false;
            let samples = std::array::from_fn(|z| {
                std::array::from_fn(|x| {
                    let [u, v] = [x, z].map(|n| n as f32 / BANK_STEPS as f32);
                    let p = [i as f32 + u, j as f32 + v].map(|n| (n - MID) / STEP as f32 * scale);
                    let base = bilinear(coarse, u, v);
                    let value =
                        base + (shore(p) / scale - base) * smooth((0.9 - base.abs()) / 0.35);
                    wet |= value < 0.;
                    dry |= value >= 0.;
                    value
                })
            });
            banks.push(Some(Box::new(Bank {
                samples,
                mixed: wet && dry,
            })));
        }
        banks
    }

    pub fn bank_cell(&self, p: Point) -> bool {
        self.banks[self.cell(p).0]
            .as_ref()
            .is_some_and(|bank| bank.mixed)
    }
}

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

    /// Match the fine bank samples used by map picking.
    pub fn contains(&self, p: Point, scale: f32) -> bool {
        let [x, z] = p.map(|v| v / scale);
        if (self.pos[0] - x).abs().max((self.pos[1] - z).abs()) > 2.5 {
            return false;
        }
        let step = (STEP * BANK_STEPS) as f32;
        let [a, b] = [x, z].map(|v| (v * step).floor() / step);
        let row = |y| {
            let l = self.distance([a, y]);
            l + (self.distance([a + step.recip(), y]) - l) * step * (x - a)
        };
        let top = row(b);
        top + (row(b + step.recip()) - top) * step * (z - b) < 0.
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
                .min(inlet([-0.72, -1.48], 0.58))
                .min(inlet([1.15, -0.90], 0.56)),
            Inlet => bank.min(inlet([-0.87, -1.33], 0.62)),
            Bend => bank.min(inlet([1.07, -0.88], 0.56)),
            Broad => bank,
        };
        let bank = if reach < 3. {
            let relief = eroded_bank(vec2(x, z) * (3.2 / d));
            valley + 0.35 * relief * smooth((0.9 - p[1]) * 2.) * smooth(3. - reach)
        } else {
            valley
        };
        bank.max(p[1] - 1.) * d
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
        // Run the ramp beyond the pump house (206 m from the dam) before
        // turning east, leaving the full shoulder clear of the building.
        let gate = dam + forward * 224.;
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
        // Cinder Airport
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
    fn vehicles_can_drive_the_service_lane_to_every_pump_court() {
        for index in 0..COUNT {
            for map in [scenery(index), get(index)] {
                for (lake, lane) in map.reservoirs.iter().zip(map.plant_lanes()) {
                    for &[a, b] in lane.array_windows::<2>() {
                        assert!(
                            map.segment_open(a.into(), b.into()),
                            "{} on {} at {} m, {a} to {b}",
                            lake.name,
                            map.name,
                            map.size
                        );
                        assert!(
                            map.paved(a.midpoint(b).into()),
                            "unpaved approach to {} on {}",
                            lake.name,
                            map.name
                        );
                    }
                }
            }
        }
    }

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

#[test]
fn black_isle_river_banks_vary_independently_along_a_straight_reach() {
    let map = get(0);
    let scale = map.size / 100.;
    // Between the two authored bends, measure the water width every 100 m.
    let widths = (6..38).map(|i| {
        let z = i as f32 * 0.5 * scale;
        (-180..-40)
            .filter(|&x| map.shore([x as f32 * 0.1 * scale, z]) < 0.)
            .count()
    });
    assert!(widths.clone().max().unwrap() - widths.min().unwrap() >= 6);
}

#[test]
fn reservoir_banks_have_detail_between_height_samples() {
    let map = get(0);
    let scale = map.size / 100.;
    let [x, z] = map.reservoirs[0].centre(scale);
    let mut deviation = 0_f32;
    for i in -4..4 {
        for j in -4..4 {
            let distances = [0., 0.25, 0.5].map(|dx| {
                map.shore([
                    x + (i as f32 * 0.5 + dx) * scale,
                    z + j as f32 * 0.5 * scale,
                ])
            });
            let [a, b, c] = distances;
            if a.signum() != c.signum() {
                deviation = deviation.max((b - (a + c) * 0.5).abs());
            }
        }
    }
    assert!(
        deviation > 5.,
        "largest mid-edge deviation was {deviation} m"
    );
}

#[test]
fn every_board_keeps_the_new_headlands_reachable() {
    for map in (0..COUNT).map(get) {
        let survey = map.ground_survey();
        assert_eq!(
            survey.detached_land, 0,
            "{} near {:?}",
            map.name, survey.first_detached
        );
    }
}

#[test]
fn movement_rejects_shortcuts_across_small_inlets() {
    let map = get(0);
    let step = map.size / (SIDE - 1) as f32;
    let mut inlets = 0;
    for j in 0..SIDE - 1 {
        for i in 0..SIDE - 1 {
            let [x, z] = [i, j].map(|v| (v as f32 - MID) * step);
            let a = [x, z];
            let b = [x + step, z + step];
            if map.ground(a) && map.ground(b) && !map.ground(interpolate(a, b, 0.5)) {
                assert!(!map.ground_segment(a, b));
                assert!(!map.ground_segment(b, a));
                inlets += 1;
            }
        }
    }
    assert!(inlets > 0);
}
