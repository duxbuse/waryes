//! A deterministic ground graph over the authored terrain. Precompute valid
//! moves once, so detours never depend on entity order or frame rate.
mod clearance;
mod local;
mod reachability;
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};
const N: usize = 101;
const DIR: [isize; 8] = [1, 101, -1, -101, 102, 100, -102, -100];

#[derive(Clone, Copy, Debug, Default)]
struct Tile {
    links: u8,
    on_road: bool,
}

#[derive(Debug, Default)]
pub(super) struct Graph(Vec<Tile>);

impl Graph {
    pub(super) fn read(map: &Map) -> Self {
        let mut tiles = vec![Tile::default(); N * N];
        for index in 0..tiles.len() {
            let p = map.point(index);
            if !map.ground(p) {
                continue;
            }
            tiles[index].on_road = map.paved(p);
            for (d, k) in DIR.iter().enumerate().filter(|&(_, k)| *k > 0) {
                let j = index.wrapping_add_signed(*k);
                if j >= tiles.len() || (j % N).abs_diff(index % N) > 1 {
                    continue;
                }
                let q = map.point(j);
                if map.ground(q) && (map.shore(p) > map.size * 0.02 || map.ground_segment(p, q)) {
                    tiles[index].links |= 1 << d;
                    tiles[j].links |= 1 << (d ^ 2);
                }
            }
        }
        Graph(tiles)
    }
}

impl Map {
    fn point(&self, index: usize) -> Point {
        [index % N, index / N].map(|v| (v as f32 - 50.) * (self.size / 100.))
    }
    fn attaches(&self, p: Point) -> Option<usize> {
        let [x, z] = p.map(|c| (c * 100. / self.size + 50.).round() as usize);
        let center = x + z * N;
        if self.graph.0[center].links != 0 && self.ground_segment(p, self.point(center)) {
            return Some(center);
        }
        (z.saturating_sub(2)..=(z + 2).min(N - 1))
            .flat_map(|j| (x.saturating_sub(2)..=(x + 2).min(N - 1)).map(move |i| j * N + i))
            .filter(|&id| self.graph.0[id].links != 0 && self.ground_segment(p, self.point(id)))
            .min_by(|&a, &b| length(p, self.point(a)).total_cmp(&length(p, self.point(b))))
    }
    fn across(&self, a: Point, b: Point, test: impl Fn(Point) -> bool) -> bool {
        let steps = (length(a, b) * 600. / self.size).ceil().max(1.) as usize;
        (0..=steps).all(|i| test(interpolate(a, b, i as f32 / steps as f32)))
    }

    /// An empty path rejects an illegal destination. Normal travel takes a
    /// direct line when possible. Fast orders trade distance for paved roads.
    pub fn route(&self, from: Point, to: Point, fast: bool) -> Vec<Point> {
        if !self.walkable(to) {
            return Vec::new();
        }
        self.refine(from, self.broad_path(from, to, fast))
    }
    /// Check both the continuous shoreline and the swept footprint. Checking
    /// only the endpoints would allow a unit to cross an intervening trunk.
    pub fn segment_open(&self, from: Point, to: Point) -> bool {
        self.ground_segment(from, to)
            && self.obstacles.collision(from, to, |_, _, _| true).is_none()
    }
    fn broad_path(&self, from: Point, to: Point, fast: bool) -> Vec<Point> {
        if !self.ground(from) || !self.ground(to) {
            return vec![];
        }
        if (!fast || length(from, to) < self.size / 100.) && self.ground_segment(from, to) {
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
                        // Don't cut across the inside of a bend on fast orders.
                        if fast && !self.across(anchor, b, |p| self.paved(p)) {
                            let v = length(anchor, path[j]) + length(path[j], b);
                            if v > length(anchor, b) + 0.001 * self.size {
                                break;
                            }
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
            let tile = self.graph.0[at];
            for (d, k) in DIR.iter().enumerate() {
                if tile.links & (1 << d) == 0 {
                    continue;
                }
                let next = at.wrapping_add_signed(*k);
                let paved = tile.on_road && self.graph.0[next].on_road;
                let total =
                    cost + (if d < 4 { 10 } else { 14 }) * if fast && !paved { 2 } else { 1 };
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
        let turn = [9000., -4000.];
        assert!(map.walkable(gate) && map.walkable(turn));
        assert!(!map.segment_open(gate, turn));
        assert!(!map.segment_open(turn, gate));
        assert!(map.segment_open([-12000., -4000.], [12000., -4000.]));
        for fast in [false, true] {
            let target = [44000., -36000.];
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
