//! A deterministic ground graph over the authored terrain. Precompute valid
//! moves once, so detours never depend on entity order or frame rate.
mod clearance;
mod lanes;
mod local;
mod reachability;
use super::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::RwLock,
};
const N: usize = 101;
const DIR: [isize; 8] = [1, 101, -1, -101, 102, 100, -102, -100];

#[derive(Clone, Copy, Debug, Default)]
struct Tile {
    position: Point,
    links: u8,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct RouteKey {
    from: [u32; 2],
    to: [u32; 2],
    field_cost: u32,
    prefer_roads: bool,
}

#[derive(Debug, Default)]
pub(super) struct Graph {
    route_costs: RwLock<HashMap<RouteKey, f32>>,
    tiles: Vec<Tile>,
    network: lanes::Network,
}

impl Graph {
    pub(super) fn read(map: &Map) -> Self {
        let mut tiles: Vec<_> = (0..N * N)
            .map(|i| Tile {
                position: map.route_node(i),
                links: 0,
            })
            .collect();
        for index in 0..tiles.len() {
            let p = tiles[index].position;
            if !map.ground(p) {
                continue;
            }
            for (d, k) in DIR.iter().enumerate().filter(|&(_, k)| *k > 0) {
                let j = index.wrapping_add_signed(*k);
                if j >= tiles.len() || (j % N).abs_diff(index % N) > 1 {
                    continue;
                }
                let q = tiles[j].position;
                if map.ground(q) && (map.shore(p) > map.size * 0.02 || map.ground_segment(p, q)) {
                    tiles[index].links |= 1 << d;
                    tiles[j].links |= 1 << (d ^ 2);
                }
            }
        }
        Graph {
            tiles,
            network: lanes::Network::read(map),
            route_costs: RwLock::default(),
        }
    }
}

impl Map {
    fn point(&self, index: usize) -> Point {
        self.graph.tiles[index].position
    }
    // The navigation grid is coarser than a deck. Carry the nearest
    // row of waypoints along the bridge and onto both dry abutments.
    // Every link is still checked against the continuous ground.
    fn route_node(&self, index: usize) -> Point {
        let step = self.size / 100.;
        let p = [index % N, index / N].map(|v| (v as f32 - 50.) * step);
        if self.shore(p) < step
            && self.road_distance(p) < step * 1.2
            && let Some(edge) = self.nearest_highway(p)
        {
            let q = project(p, edge);
            if length(p, q) <= step * 0.71 {
                return q;
            }
        }
        p
    }
    fn attaches(&self, p: Point) -> Option<usize> {
        let [x, z] = p.map(|c| (c * 100. / self.size + 50.).round() as usize);
        let center = x + z * N;
        if self.graph.tiles[center].links != 0 && self.ground_segment(p, self.point(center)) {
            return Some(center);
        }
        (z.saturating_sub(2)..=(z + 2).min(N - 1))
            .flat_map(|j| (x.saturating_sub(2)..=(x + 2).min(N - 1)).map(move |i| j * N + i))
            .filter(|&id| self.graph.tiles[id].links != 0 && self.ground_segment(p, self.point(id)))
            .min_by(|&a, &b| length(p, self.point(a)).total_cmp(&length(p, self.point(b))))
    }
    /// An empty path rejects an illegal destination. Normal travel takes a
    /// direct line when possible. Fast orders trade distance for paved roads.
    pub fn route(&self, from: Point, to: Point, fast: bool) -> Vec<Point> {
        // Requests without a unit use the original 2:1 field cost.
        self.route_with_field_cost(from, to, if fast { 2. } else { 1. })
    }

    /// Cost of a metre off the road, relative to a metre on pavement.
    pub(crate) fn route_with_field_cost(
        &self,
        from: Point,
        to: Point,
        field_cost: f32,
    ) -> Vec<Point> {
        if !self.walkable(from) || !self.walkable(to) {
            return Vec::new();
        }
        let direct = self.refine(from, self.broad_path(from, to));
        self.prefer_pavement(from, to, field_cost, direct)
    }

    /// Equivalent metres at road speed on the actual ordered route. The map is
    /// immutable. Reuse the geometry when several commanders, cards or HUD
    /// frames ask about the same trip, but never cache live queue times.
    pub(crate) fn reinforcement_cost(
        &self,
        from: Point,
        to: Point,
        field_cost: f32,
        prefer_roads: bool,
    ) -> f32 {
        if self.damage.is_some() {
            let path =
                self.route_with_field_cost(from, to, if prefer_roads { field_cost } else { 1. });
            return self.travel_cost(from, &path, field_cost);
        }
        let key = RouteKey {
            from: from.map(f32::to_bits),
            to: to.map(f32::to_bits),
            field_cost: field_cost.to_bits(),
            prefer_roads,
        };
        let cache = &self.graph.route_costs;
        if let Some(&cost) = cache.read().unwrap().get(&key) {
            return cost;
        }
        let path = self.route_with_field_cost(from, to, if prefer_roads { field_cost } else { 1. });
        let cost = self.travel_cost(from, &path, field_cost);
        let mut saved = cache.write().unwrap();
        // Arbitrary rally points and moving escorts should not grow the
        // per-map cache indefinitely.
        if saved.len() >= 4096 {
            saved.clear();
        }
        saved.insert(key, cost);
        cost
    }

    /// Compare a legal route against the road network without repeating the
    /// initial ground search. Both costs include the final local detours.
    pub(crate) fn prefer_pavement(
        &self,
        from: Point,
        to: Point,
        field_cost: f32,
        direct: Vec<Point>,
    ) -> Vec<Point> {
        if field_cost <= 1. {
            return direct;
        }
        let limit = self.travel_cost(from, &direct, field_cost);
        let waypoints = self.road_path(from, to, field_cost, limit);
        let road = self.refine(from, waypoints);
        if self.travel_cost(from, &road, field_cost) < limit {
            road
        } else {
            direct
        }
    }
    /// Check both the continuous shoreline and the swept footprint. Checking
    /// only the endpoints would allow a unit to cross an intervening trunk.
    pub fn segment_open(&self, from: Point, to: Point) -> bool {
        self.ground_segment(from, to) && self.obstacles.collision(self, from, to).is_none()
    }
    fn broad_path(&self, from: Point, to: Point) -> Vec<Point> {
        if self.ground_segment(from, to) {
            return vec![to];
        }
        let (Some(start), Some(goal)) = (self.attaches(from), self.attaches(to)) else {
            return vec![];
        };
        let mut costs = vec![u32::MAX; N * N];
        let mut via = vec![0u16; N * N];
        let mut open = BinaryHeap::new();
        costs[start] = 0;
        open.push(Reverse((0, 0, start)));
        while let Some(Reverse((_, cost, at))) = open.pop() {
            if at == goal {
                let mut path = vec![to];
                let mut here = goal;
                loop {
                    let p = self.point(here);
                    if path.last() != Some(&p) && p != from {
                        path.push(p);
                    }
                    if here == start {
                        break;
                    }
                    here = via[here] as usize;
                }
                path.reverse();
                let mut condensed = vec![];
                let mut anchor = from;
                let mut i = 0;
                while i < path.len() {
                    let mut j = i;
                    while j + 1 < path.len() {
                        let b = path[j + 1];
                        if !self.ground_segment(anchor, b) {
                            break;
                        }
                        j += 1;
                    }
                    condensed.push(path[j]);
                    anchor = path[j];
                    i = j + 1;
                }
                return condensed;
            }
            if cost != costs[at] {
                continue;
            }
            let tile = self.graph.tiles[at];
            for (d, k) in DIR.iter().enumerate() {
                if tile.links & (1 << d) == 0 {
                    continue;
                }
                let next = at.wrapping_add_signed(*k);
                let total = cost + if d < 4 { 10 } else { 14 };
                if total < costs[next] {
                    costs[next] = total;
                    via[next] = at as u16;
                    let dx = (goal % N).abs_diff(next % N) as u32;
                    let dz = (goal / N).abs_diff(next / N) as u32;
                    let lower_bound = 10 * dx.max(dz) + 4 * dx.min(dz);
                    open.push(Reverse((total + lower_bound, total, next)));
                }
            }
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_corner_cannot_be_cut_by_a_long_shortcut() {
        let map = get(3);
        let gate = map.entries[0][1];
        let at = |x, z| [x, z].map(|v| v * map.size / 100.);
        let turn = at(9., -4.);
        assert!(map.walkable(gate) && map.walkable(turn));
        assert!(!map.segment_open(gate, turn));
        assert!(!map.segment_open(turn, gate));
        assert!(map.segment_open(at(-12., -4.), at(12., -4.)));
        for fast in [false, true] {
            let target = at(44., -36.);
            let path = map.route(gate, target, fast);
            assert_eq!(path.last(), Some(&target));
            let mut from = gate;
            for to in path {
                let n = length(from, to).ceil() as usize;
                for i in 0..=n {
                    let p = interpolate(from, to, i as f32 / n as f32);
                    assert!(map.walkable(p), "{from:?} → {to:?} crosses water at {p:?}");
                }
                from = to;
            }
        }
    }
}
