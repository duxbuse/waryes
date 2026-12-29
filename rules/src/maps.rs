//! Five authored battlefields. The source coordinates in each plate are
//! percentages of the width, with the origin at the centre. Gameplay always
//! uses metres. Heights, roads, crossings and cover are shared with Bevy.
use std::sync::{Arc, OnceLock};
mod damage;
pub use damage::{Crater, Terrain};

pub mod airfield;
mod atlas;
mod landmarks;
pub use atlas::PLAYABLE_SIZE;
pub use landmarks::{Landmark, LandmarkKind};
pub mod districts;
mod navigation;
mod noise;
mod parks;
mod railways;
mod relief;
mod roads;
pub use roads::TownStreets;
mod water;
pub use parks::Park;
pub use railways::{Extension, Railway, Route, Stop};
pub use water::{BANK_STEPS, Reservoir};
mod obstacles;
mod sight;
mod trees;
pub use trees::{TRAIL_TREES, trail};
#[cfg(test)]
mod tests;

pub type Point = [f32; 2];
pub const COUNT: usize = 5;
const STEP: usize = 2;
const SIDE: usize = 100 * STEP + 1;
const MID: f32 = (SIDE / 2) as f32;
pub const ROAD_RADIUS: f32 = 0.95;
pub const HIGHWAY_WIDTH: f32 = 22.;
/// Physical deck including a three-metre shoulder on each side, in playable metres.
pub const BRIDGE_WIDTH: f32 = HIGHWAY_WIDTH + 6.;
pub const LOCAL_WIDTH: f32 = 11.;
pub const STREET_WIDTH: f32 = 13.;
/// Offset from the road centre in scenery metres, outside the widened verge.
pub const GATEHOUSE_OFFSET: f32 = 39.;
pub const WOODLAND_THRESHOLD: f32 = 0.1;
/// Maximum horizontal spotting distance under a canopy or intact roof.
pub const OVERHEAD_COVER_RANGE: f32 = 100.;
/// Distinct tree crowns a ground sight line can cross before it is blocked.
pub const OPEN_TREE_LIMIT: usize = 1;
pub const WOODLAND_TREE_LIMIT: usize = 2;
/// Maximum number of intervening crowns that still allow partial air sight.
pub const AIR_TREE_LIMIT: usize = 1;
pub const TREE_SIGHT_FACTOR: f32 = 0.65;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirSight {
    Clear,
    Partial,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookout {
    Ground,
    Skimmer,
    Airborne,
}

pub fn get(index: usize) -> &'static Map {
    static MAPS: [OnceLock<Map>; COUNT] = [const { OnceLock::new() }; COUNT];
    MAPS[index].get_or_init(|| {
        let mut map = read_scenery(index);
        map.resize(PLAYABLE_SIZE as f32);
        map
    })
}

/// Each cumulative layout shares the atlas, tracks and navigation graph.
pub(crate) fn match_map(index: usize, shift: i8) -> &'static Map {
    const LIMIT: i8 = crate::MAX_RELAY_SHIFTS;
    const LAYOUTS: usize = 2 * LIMIT as usize + 1;
    static SHIFTED: [[OnceLock<Map>; LAYOUTS]; COUNT] =
        [const { [const { OnceLock::new() }; LAYOUTS] }; COUNT];
    if shift == 0 || !(-LIMIT..=LIMIT).contains(&shift) {
        return get(index);
    }
    SHIFTED[index][(shift + LIMIT) as usize].get_or_init(|| {
        let base = get(index);
        let mut map = base.clone();
        for zone in Arc::make_mut(&mut map.zones) {
            zone.pos[0] += crate::RELAY_SHIFT_METRES as f32 * f32::from(shift);
            zone.objective = base.capture_destination(zone);
        }
        map
    })
}

impl Map {
    /// Keep the physical rectangle exact. A river or building under the new
    /// centre should never send commanders to a point outside that rectangle.
    fn capture_destination(&self, zone: &Zone) -> Point {
        if self.walkable(zone.pos) {
            return zone.pos;
        }
        let [x, z] = zone.pos;
        let [w, h] = zone.size.map(|n| (n / 100.) as i32);
        (-w..=w)
            .flat_map(|i| (-h..=h).map(move |j| (i, j)))
            .map(|(i, j)| ([x + i as f32 * 50., z + j as f32 * 50.], i * i + j * j))
            .filter(|&(p, _)| self.walkable(p))
            .min_by_key(|&(_, d)| d)
            .expect("each authored relay layout has accessible ground")
            .0
    }
}

// Bake the atlas at its design scale so fixed-size freight yards, farms,
// reservoir courts and their road approaches still fit together. Terrain
// meshes use normalized coordinates. Gameplay uses their scaled metres.
fn read_scenery(index: usize) -> Map {
    Map::read(
        &atlas::Plate {
            size: 45_000,
            ..atlas::PLATES[index]
        },
        Some(index),
    )
}

pub fn scenery(index: usize) -> &'static Map {
    static ART: [OnceLock<Map>; COUNT] = [const { OnceLock::new() }; COUNT];
    ART[index].get_or_init(|| read_scenery(index))
}

/// An empty, fully paved yard. Overlapping road widths let the ordinary
/// pavement and clearance queries work unchanged throughout the preview.
pub(crate) fn driving_yard() -> &'static Map {
    static YARD: OnceLock<Map> = OnceLock::new();
    YARD.get_or_init(|| {
        let mut map = Map::read(
            &atlas::Plate {
                name: "Muster",
                description: "",
                // Leave room outside the gates for jet turn circles.
                size: 4000,
                flags: &[],
                gates: [[(0, 0); 3]; 2],
                route: &[],
                lanes: &[],
                water: &[],
                relief: relief::Relief::HalfTurn(&[]),
                groves: &[],
                towns: &[],
            },
            None,
        );
        let half = map.size * 0.5;
        let count = (map.size / HIGHWAY_WIDTH).ceil() as usize;
        map.atlas_mut().roads = (0..=count)
            .map(|i| {
                let z = i as f32 * map.size / count as f32 - half;
                [[-half, z], [half, z]]
            })
            .collect();
        map.atlas_mut().graph = navigation::Graph::read(&map);
        map
    })
}

/// Water radii and centreline segments in atlas coordinates for map art.
/// Orient a whole course north to south so bends retain their direction.
pub fn watercourses(index: usize) -> impl Iterator<Item = (f32, [Point; 2])> {
    atlas::PLATES[index]
        .water
        .iter()
        .flat_map(|&(radius, path)| {
            let reverse = path
                .first()
                .zip(path.last())
                .is_some_and(|(a, b)| a.1 > b.1);
            path.array_windows().map(move |&[a, b]| {
                let edge = if reverse { [b, a] } else { [a, b] };
                (radius, edge.map(|(x, z)| [x as f32, z as f32]))
            })
        })
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub name: &'static str,
    pub pos: Point,
    /// Walkable destination inside the rectangle, even when its centre is water.
    pub objective: Point,
    pub size: Point,
    pub points: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Hamlet,
    Keep,
    Foundry,
    Block,
    Shrine,
    Tank,
}
/// Civilian land use. The original landmark style still determines the
/// dimensions and the four entrances used by movement and garrisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settlement {
    Grain,
    Orchard,
    Dairy,
    Market,
    Mill,
    Abbey,
    Fortress,
    Works,
    Depot,
    Exchange,
    Steelworks,
    Port,
}

impl Settlement {
    pub fn is_farm(self) -> bool {
        matches!(self, Self::Grain | Self::Orchard | Self::Dairy)
    }
    pub fn is_city(self) -> bool {
        matches!(self, Self::Exchange | Self::Steelworks | Self::Port)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Grain => "Grain village",
            Self::Orchard => "Orchard village",
            Self::Dairy => "Dairy village",
            Self::Market => "Market town",
            Self::Mill => "Mill town",
            Self::Abbey => "Cathedral town",
            Self::Fortress => "Garrison town",
            Self::Works => "Industrial town",
            Self::Depot => "Freight hub",
            Self::Exchange => "Financial city",
            Self::Steelworks => "Steel city",
            Self::Port => "Freight city",
        }
    }
}

#[derive(Debug)]
pub struct Building {
    pub name: &'static str,
    pub settlement: Settlement,
    pub pos: Point,
    pub size: Point,
    pub style: Style,
}
impl Building {
    /// Through-streets run one half block west and north of the landmark.
    /// West, east, north, south, in world coordinates even for mirrored sites.
    pub fn portals(&self) -> [Point; 4] {
        let [x, z] = self.pos;
        let [w, d] = self.size;
        [
            [x - w * 0.5, z - d / 14.],
            [x + w * 0.5, z - d / 14.],
            [x - w / 14., z - d * 0.5],
            [x - w / 14., z + d * 0.5],
        ]
    }
}

#[derive(Debug)]
pub struct Grove {
    pub pos: Point,
    pub radii: Point,
}

#[derive(Clone, Copy, Default, Debug)]
struct Sample {
    y: f32,
    shore: f32,
    road: f32,
    secondary: f32,
    cover: f32,
}

/// A cheap snapshot for a movement or sight pass. Every match shares the
/// immutable atlas, while impacts replace just that match's spatial index.
#[derive(Clone, Debug)]
pub struct Map {
    pub zones: Arc<[Zone]>,
    atlas: Arc<Atlas>,
    damage: Option<Arc<damage::Cells>>,
}

impl std::ops::Deref for Map {
    type Target = Atlas;
    fn deref(&self) -> &Atlas {
        &self.atlas
    }
}

impl Map {
    fn atlas_mut(&mut self) -> &mut Atlas {
        Arc::get_mut(&mut self.atlas).expect("only change the atlas during map construction")
    }
}

#[derive(Debug)]
pub struct Atlas {
    pub index: Option<usize>,
    pub name: &'static str,
    pub description: &'static str,
    pub size: f32,
    pub buildings: Vec<Building>,
    pub entries: [Vec<Point>; 2],
    pub roads: Vec<[Point; 2]>,
    /// Paved intercity roads and feeders, ending at the town portals.
    pub secondary_roads: Vec<[Point; 2]>,
    /// Street plans in atlas coordinates, fixed before the map is scaled.
    pub town_streets: Vec<TownStreets>,
    pub groves: Vec<Grove>,
    pub parks: &'static [Park],
    pub reservoirs: &'static [Reservoir],
    railway: Railway,
    plant_lanes: Vec<[glam::Vec2; 3]>,
    samples: Vec<Sample>,
    banks: Vec<Option<Box<water::Bank>>>,
    obstacles: obstacles::Obstacles,
    graph: navigation::Graph,
    skyline: sight::Skyline,
}

fn interpolate(a: Point, b: Point, t: f32) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn length(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn project(p: Point, [a, b]: [Point; 2]) -> Point {
    let [x, z] = [b[0] - a[0], b[1] - a[1]];
    let t = (((p[0] - a[0]) * x + (p[1] - a[1]) * z) / (x * x + z * z)).clamp(0., 1.);
    interpolate(a, b, t)
}
fn offset(p: Point, edge: [Point; 2]) -> f32 {
    let q = project(p, edge);
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Map {
    fn read(plate: &atlas::Plate, map_index: Option<usize>) -> Self {
        let scale = plate.size as f32 / 100.;
        let metres = |(x, z): (i16, i16)| [x as f32 * scale, z as f32 * scale];
        let lines = |chain: &[(i16, i16)]| {
            chain
                .windows(2)
                .map(|p| [metres(p[0]), metres(p[1])])
                .collect::<Vec<_>>()
        };
        let water = plate
            .water
            .iter()
            .flat_map(|(r, chain)| lines(chain).into_iter().map(|edge| (*r * scale, edge)))
            .collect::<Vec<_>>();
        let atlas = Atlas {
            index: map_index,
            name: plate.name,
            parks: map_index.map_or(&[], parks::parks),
            reservoirs: map_index.map_or(&[], water::reservoirs),
            description: plate.description,
            size: plate.size as f32,
            entries: plate.gates.map(|g| g.map(metres).into()),
            roads: plate.route.iter().flat_map(|c| lines(c)).collect(),
            secondary_roads: Vec::new(),
            town_streets: Vec::new(),
            buildings: plate
                .towns
                .iter()
                .map(|&(x, z, style, settlement, name)| {
                    let [w, d] = match style {
                        Style::Hamlet => [1.68, 1.35],
                        Style::Block => [2.35, 1.8],
                        Style::Keep => [2.4, 2.4],
                        Style::Foundry => [3.1, 2.05],
                        Style::Shrine => [1.9, 2.8],
                        Style::Tank => [2.15, 2.15],
                    };
                    // The southern city block must fit the full freight apron
                    // and western sheds. Farms need room for the co-op and
                    // working fields inside the woodland clearing.
                    let size = match map_index {
                        Some(_) if settlement.is_city() => {
                            [(w * scale).max(1600.), (d * scale).max(1500.)]
                        }
                        Some(_) if settlement.is_farm() => {
                            [(w * scale).max(1260.), (d * scale).max(1000.)]
                        }
                        _ => [w * scale, d * scale],
                    };
                    Building {
                        name,
                        settlement,
                        pos: metres((x, z)),
                        size,
                        style,
                    }
                })
                .collect(),
            groves: plate
                .groves
                .iter()
                .map(|&(x, z, w, h)| Grove {
                    pos: metres((x, z)),
                    radii: metres((w, h)),
                })
                .collect(),
            railway: Railway::default(),
            plant_lanes: Vec::new(),
            banks: Vec::new(),
            samples: Vec::with_capacity(SIDE * SIDE),
            obstacles: obstacles::Obstacles::default(),
            graph: navigation::Graph::default(),
            skyline: sight::Skyline::default(),
        };

        let mut map = Self {
            zones: plate
                .flags
                .iter()
                .map(|&(name, x, z, w, h, points)| Zone {
                    name,
                    pos: metres((x, z)),
                    objective: metres((x, z)),
                    size: metres((w, h)),
                    points,
                })
                .collect(),
            atlas: Arc::new(atlas),
            damage: None,
        };
        for chain in plate.lanes {
            let nodes: Vec<_> = chain.iter().copied().map(metres).collect();
            map.connect_towns(&nodes);
        }
        let mut streets = map.secondary_roads.clone();
        for town in &map.buildings {
            let [west, east, north, south] = town.portals();
            streets.extend([[west, east], [north, south]]);
        }

        // Sample the fixed outlines once. The half-percent lattice supports
        // constant-time terrain queries by large groups of moving units.
        let reservoirs = map.reservoirs;
        let shore_at = |p: Point| {
            let distance = water
                .iter()
                .map(|&(r, edge)| offset(p, edge) - r)
                .fold(plate.size as f32, f32::min);
            let Some(index) = map_index else {
                return distance;
            };
            let bank = water::channel(index, p.map(|v| v / scale), distance / scale);
            water::shore(reservoirs, p, scale).min(bank * scale)
        };
        let heights = plate.relief.bake();
        for j in 0..SIDE {
            for i in 0..SIDE {
                let p = [i, j].map(|n| (n as f32 - MID) / STEP as f32 * scale);
                let road = map
                    .roads
                    .iter()
                    .map(|&edge| offset(p, edge))
                    .fold(map.size, f32::min);
                let shore = shore_at(p);
                let peak = heights[j * SIDE + i] * scale;
                let mut y = peak * smooth(shore / (7. * scale));
                let mut cover = map
                    .groves
                    .iter()
                    .map(|g| g.cover(p))
                    .fold(0., f32::max)
                    .max(parks::cover(map.parks, p, scale))
                    * smooth((road / scale - 0.75) * 1.5)
                    * smooth(shore / scale);
                if let Some(index) = map_index {
                    let unit = map.size / PLAYABLE_SIZE as f32;
                    let metres = p.map(|n| n / unit);
                    y = relief::grade(index, metres.into(), y, unit, &mut cover);
                    if index == airfield::BOARD {
                        // A clear, graded strip inside the perimeter roads,
                        // feathering back to the cathedral hillside over 400 m.
                        let outside = airfield::outside(metres);
                        y *= smooth(outside / 400.);
                        cover *= smooth(outside / 200.);
                    }
                }
                // Keep gatehouse yards clear of tree trunks and canopy.
                if map
                    .entries
                    .iter()
                    .flatten()
                    .any(|&[x, z]| p[0] * x.signum() >= x.abs() && (z - p[1]).abs() <= 1.5 * scale)
                {
                    cover = 0.;
                }
                let sample = Sample {
                    y,
                    shore,
                    road,
                    secondary: streets
                        .iter()
                        .map(|&edge| offset(p, edge))
                        .fold(map.size, f32::min),
                    cover,
                };
                map.atlas_mut().samples.push(sample);
            }
        }
        map.atlas_mut().banks = map.bake_banks(shore_at);
        if let Some(index) = map_index {
            map.atlas_mut().railway = Railway::read(&map, index);
            map.atlas_mut().plant_lanes = map.plan_water_lanes();
            map.atlas_mut().obstacles = obstacles::Obstacles::read(&map, index);
            map.atlas_mut().town_streets = map.plan_streets(index);
        } else {
            // Scaled prototypes have the original landmark footprints only.
            map.atlas_mut().skyline = sight::Skyline::read(&map);
        }
        map.atlas_mut().graph = navigation::Graph::read(&map);
        map
    }

    fn resize(&mut self, width: f32) {
        let factor = width / self.size;
        let scale = |p: &mut Point| *p = p.map(|v| v * factor);
        for z in Arc::make_mut(&mut self.zones) {
            scale(&mut z.pos);
            z.objective = z.pos;
            scale(&mut z.size);
        }
        let atlas = self.atlas_mut();
        atlas.size = width;
        for s in &mut atlas.samples {
            s.y *= factor;
            s.shore *= factor;
            s.road *= factor;
            s.secondary *= factor;
        }
        let mut portals = Vec::new();
        for b in &mut atlas.buildings {
            let mut original = b.portals();
            original.iter_mut().for_each(scale);
            scale(&mut b.pos);
            scale(&mut b.size);
            portals.extend(original.into_iter().zip(b.portals()));
        }
        for g in &mut atlas.groves {
            scale(&mut g.pos);
            scale(&mut g.radii);
        }
        atlas.entries.iter_mut().flatten().for_each(scale);
        atlas
            .roads
            .iter_mut()
            .chain(&mut atlas.secondary_roads)
            .flatten()
            .for_each(scale);
        // Keep road nodes bit-identical to exits computed in playable metres.
        for endpoint in atlas.secondary_roads.iter_mut().flatten() {
            if let Some((_, portal)) = portals.iter().find(|(old, _)| old == endpoint) {
                *endpoint = *portal;
            }
        }
        for p in atlas.plant_lanes.iter_mut().flatten() {
            *p *= factor;
        }
        atlas.railway.resize(factor);
        atlas.obstacles.resize(factor);
        self.atlas_mut().graph = navigation::Graph::read(self);
    }

    fn cell(&self, p: Point) -> (usize, Point) {
        let [x, z] = p.map(|v| (v * (2. * MID / self.size) + MID).clamp(0., 2. * MID));
        let i = (x as usize).min(SIDE - 2);
        let j = (z as usize).min(SIDE - 2);
        (j * SIDE + i, [x - i as f32, z - j as f32])
    }

    fn value(&self, p: Point, get: impl Fn(Sample) -> f32) -> f32 {
        let (index, [u, v]) = self.cell(p);
        let pair = |k| {
            let a = get(self.samples[k]);
            a + (get(self.samples[k + 1]) - a) * u
        };
        let lo = pair(index);
        lo + (pair(index + SIDE) - lo) * v
    }

    pub fn height(&self, p: Point) -> f32 {
        self.original_height(p) - self.crater_depth(p)
    }

    /// Plane of the terrain triangle under p. The mesh splits each quad
    /// from northwest to southeast.
    fn original_height(&self, p: Point) -> f32 {
        let (index, [u, v]) = self.cell(p);
        let along = if u > v { 1 } else { SIDE };
        self.samples[index].y * (1. - u.max(v))
            + self.samples[index + along].y * (u - v).abs()
            + self.samples[index + SIDE + 1].y * u.min(v)
    }
    /// Negative in water, positive on land. Distances are in metres.
    pub fn shore(&self, p: Point) -> f32 {
        let (k, uv) = self.cell(p);
        if let Some(bank) = &self.banks[k] {
            return bank.value(uv) * (self.size / 100.);
        }
        self.value(p, |s| s.shore)
    }
    pub fn road_distance(&self, p: Point) -> f32 {
        self.value(p, |s| s.road)
    }
    /// Keep the broad clearance for land cover. Over water only the
    /// built deck supports movement, even when it crosses a cell diagonally.
    pub fn road(&self, p: Point) -> bool {
        self.road_distance(p) <= self.size / 100. * ROAD_RADIUS
            && (self.shore(p) >= 0. || self.on_deck(p))
    }

    pub fn bridge_radius(&self) -> f32 {
        self.size * (BRIDGE_WIDTH * 0.5 / PLAYABLE_SIZE as f32)
    }

    fn nearest_highway(&self, p: Point) -> Option<[Point; 2]> {
        self.roads
            .iter()
            .copied()
            .min_by_key(|&edge| offset(p, edge).to_bits())
    }

    fn on_deck(&self, p: Point) -> bool {
        // Interpolating unsigned distances on a 100 m lattice can miss
        // a narrow bridge entirely. Use that lattice only to reject distant
        // points, then project onto the actual centre line.
        self.road_distance(p) <= self.size * 0.00354 + self.bridge_radius()
            && self
                .roads
                .iter()
                .any(|&edge| offset(p, edge) <= self.bridge_radius())
    }
    /// Interpolated metres to a secondary road or through-street.
    pub fn secondary_distance(&self, p: Point) -> f32 {
        self.value(p, |s| s.secondary)
    }
    pub fn cover(&self, p: Point) -> f32 {
        if self.cleared(p) {
            0.
        } else {
            self.value(p, |s| s.cover)
        }
    }
    /// The supporting terrain only. Use walkable for unit placement, or
    /// segment_open to test a move against the structures on top of it.
    pub fn ground(&self, p: Point) -> bool {
        p.iter().all(|v| v.abs() <= self.size * 0.5) && (self.shore(p) >= 0. || self.on_deck(p))
    }
}
