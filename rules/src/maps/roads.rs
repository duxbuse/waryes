//! Clip each authored intercity leg to its two facing streets. The rest of
//! the route through a district is a pair of avenues in the town mesh.
use super::*;

impl Map {
    pub(super) fn connect_towns(&mut self, nodes: &[Point]) {
        let end = |i: usize, toward: Point| {
            let p = nodes[i];
            if let Some(town) = self.buildings.iter().find(|b| b.pos == p) {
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
                self.roads
                    .iter()
                    .map(|&edge| project(p, edge))
                    .min_by(|&a, &b| length(a, p).total_cmp(&length(b, p)))
                    .expect("a highway spur needs an arterial")
            } else {
                p
            }
        };
        for (i, pair) in nodes.windows(2).enumerate() {
            self.secondary_roads
                .push([end(i, pair[1]), end(i + 1, pair[0])]);
        }
    }
}
