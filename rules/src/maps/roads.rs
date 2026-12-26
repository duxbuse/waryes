//! Clip each authored intercity leg to its two facing streets. The rest of
//! the route through a district is a pair of avenues in the town mesh.
use super::*;
use glam::Vec2;

#[derive(Debug)]
pub struct TownStreets {
    pub cross: [Vec2; 2],
    pub avenue: [Vec2; 8],
    /// From an otherwise unused gate to the last block on the same street.
    pub extensions: Vec<[Vec2; 2]>,
    /// Street ends without an outbound road, including the ends of extensions.
    pub dead_ends: Vec<Vec2>,
}

impl TownStreets {
    pub fn segments(&self) -> impl Iterator<Item = [Vec2; 2]> + '_ {
        std::iter::once(self.cross)
            .chain(self.avenue.array_windows::<2>().copied())
            .chain(self.extensions.iter().copied())
    }
}

impl Map {
    // Design distances determine the bends and which suburban lots fit.
    // Keep the same normalized geometry for street art and both routing scales.
    pub(super) fn plan_streets(&self, index: usize) -> Vec<TownStreets> {
        let districts = self.districts(index);
        let scale = self.size / 100.;
        let mut streets = Vec::with_capacity(self.buildings.len());
        for (id, town) in self.buildings.iter().enumerate() {
            let layout = districts.layout(id);
            let mut plan = TownStreets {
                cross: layout.cross,
                avenue: layout.avenue,
                extensions: Vec::new(),
                dead_ends: Vec::new(),
            };
            let directions = [Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y];
            for (gate, dir) in town.portals().into_iter().zip(directions) {
                if self.secondary_roads.iter().any(|road| road.contains(&gate)) {
                    continue;
                }
                let start = Vec2::from(gate) / scale;
                // The rail reserve can leave a gap before the first warehouse.
                // Only continue along aligned block edges on a clear corridor.
                let end = layout
                    .suburbs
                    .iter()
                    .flat_map(|b| b.edge)
                    .map(|corner| corner - start)
                    .filter(|v| dir.perp_dot(*v).abs() * scale < 0.01)
                    .map(|v| dir.dot(v))
                    .filter(|&along| along * scale > 0.01)
                    .max_by(f32::total_cmp)
                    .map(|along| start + dir * along)
                    .filter(|&end| self.segment_open(gate, (end * scale).into()));
                if let Some(end) = end {
                    plan.extensions.push([start, end]);
                }
                plan.dead_ends.push(end.unwrap_or(start));
            }
            streets.push(plan);
        }
        streets
    }

    pub(super) fn connect_towns(&mut self, nodes: &[Point]) {
        let atlas = self.atlas_mut();
        let end = |i: usize, toward: Point| {
            let p = nodes[i];
            if let Some(town) = atlas.buildings.iter().find(|b| b.pos == p) {
                let [west, east, north, south] = town.portals();
                let dx = toward[0] - p[0];
                let dz = toward[1] - p[1];
                if dx.abs() > dz.abs() {
                    if dx < 0. { west } else { east }
                } else if dz < 0. {
                    north
                } else {
                    south
                }
            } else if i == 0 || i + 1 == nodes.len() {
                atlas
                    .roads
                    .iter()
                    .map(|&edge| project(p, edge))
                    .min_by(|&a, &b| length(a, p).total_cmp(&length(b, p)))
                    .expect("a highway spur needs an arterial")
            } else {
                p
            }
        };
        for (i, pair) in nodes.windows(2).enumerate() {
            atlas
                .secondary_roads
                .push([end(i, pair[1]), end(i + 1, pair[0])]);
        }
    }
}
