//! Refine each bridge-to-bridge leg at street scale. Avoid allocating a grid
//! for the whole map. A clear run costs just one ray. When obstructed
//! we expand the nearest corners first, and step locally to clear clusters.
use super::*;
use glam::{Vec2, vec2};
use std::collections::HashMap;

struct Node {
    pos: Vec2,
    via: usize,
    distance: f32,
}

impl Map {
    pub(super) fn refine(&self, from: Point, waypoints: Vec<Point>) -> Vec<Point> {
        let mut path = Vec::new();
        if !self.walkable(from) {
            return path;
        }
        let mut p = from;
        for q in waypoints {
            let Some(goal) = self.nearby_ground(q) else {
                return vec![];
            };
            if !self.leg(p, goal, &mut path, 0) {
                return vec![];
            }
            p = goal;
        }
        path
    }

    // A local turn can invalidate a distant shoreline tangent. Keep the
    // original approach to the crossing if a direct detour cannot reach it.
    fn leg(&self, from: Point, to: Point, out: &mut Vec<Point>, depth: usize) -> bool {
        if self.detour(from, to, out) {
            return true;
        }
        // The far end may be in a tight courtyard. Search outwards from
        // the destination too, with separate corners and queue priorities.
        let mut tail = Vec::new();
        if self.detour(to, from, &mut tail) {
            tail.pop();
            out.extend(tail.into_iter().rev());
            out.push(to);
            return true;
        }
        // Look for an open verge around dense stands and orchard rows.
        let side = (Vec2::from(to) - Vec2::from(from))
            .normalize_or_zero()
            .perp();
        let mid = (Vec2::from(from) + Vec2::from(to)) * 0.5;
        for d in [20., 50., 100., 200., 400., 800.] {
            if d > length(from, to) {
                break;
            }
            for bend in [mid + side * d, mid - side * d] {
                let q = bend.into();
                if self.segment_open(from, q) && self.segment_open(q, to) {
                    out.extend([q, to]);
                    return true;
                }
            }
        }
        if depth >= 6 || length(from, to) < 250. {
            return false;
        }
        let mid = interpolate(from, to, 0.5);
        self.nearby_ground(mid).is_some_and(|via| {
            self.leg(from, via, out, depth + 1) && self.leg(via, to, out, depth + 1)
        })
    }

    fn detour(&self, from: Point, to: Point, out: &mut Vec<Point>) -> bool {
        if self.segment_open(from, to) {
            out.push(to);
            return true;
        }
        let end = Vec2::from(to);
        let step = (self.size / 45_000.).clamp(0.35, 1.);
        let mut nodes = vec![Node {
            pos: from.into(),
            via: 0,
            distance: 0.,
        }];
        let mut visited = HashMap::new();
        let mut open = BinaryHeap::from([Reverse((0u32, 0usize))]);
        while let Some(Reverse((_, id))) = open.pop() {
            let Node { pos, via, distance } = nodes[id];
            let key = |v: Vec2| (v * 2.).round().as_ivec2();
            if visited
                .get(&key(pos))
                .is_some_and(|&previous| previous < distance)
            {
                continue;
            }
            if nodes.len() > 4_000 {
                return false;
            }
            let hit = self.obstacles.collision(self, pos.into(), to);
            if hit.is_none() && self.ground_segment(pos.into(), to) {
                let mut backwards = vec![to];
                let mut at = id;
                while at != 0 {
                    backwards.push(nodes[at].pos.into());
                    at = nodes[at].via;
                }
                let mut anchor = from;
                while let Some(mut next) = backwards.pop() {
                    while let Some(&ahead) = backwards.last() {
                        if !self.segment_open(anchor, ahead) {
                            break;
                        }
                        next = backwards.pop().unwrap();
                    }
                    out.push(next);
                    anchor = next;
                }
                return true;
            }
            let mut try_step = |q: Vec2| {
                let cost = distance + pos.distance(q);
                let k = key(q);
                if k == key(pos)
                    || k == key(nodes[via].pos)
                    || visited.get(&k).is_some_and(|&best| best <= cost + 0.2)
                    || !self.segment_open(pos.into(), q.into())
                {
                    return false;
                }
                visited.insert(k, cost);
                let score = cost + 1.4 * q.distance(end);
                open.push(Reverse(((score * 100.) as u32, nodes.len())));
                nodes.push(Node {
                    pos: q,
                    via: id,
                    distance: cost,
                });
                true
            };
            let mut advanced = false;
            // A shore or abutment, with clear terrain on the original line.
            // Rejoin that line ahead, bypassing the bend.
            if hit.is_none() {
                let axis = (end - Vec2::from(from)).normalize_or_zero();
                let projected = (pos - Vec2::from(from)).dot(axis);
                for advance in [90., 420., 1200.] {
                    let advance = advance * step;
                    let q = Vec2::from(from) + axis * (projected + advance);
                    if (q - end).dot(axis) < 0. {
                        advanced |= try_step(q);
                    }
                }
            }
            if let Some((b, t)) = hit {
                let gap = (end - pos).length() * t;
                for dir in [vec2(-1., -1.), vec2(-1., 1.), vec2(1., -1.), vec2(1., 1.)] {
                    let q = b.centre + dir * (b.half + 0.65 * step);
                    if try_step(q) && q.distance(end) < pos.distance(end) - 2. {
                        advanced = true;
                    }
                }
                if gap > 14. {
                    advanced |= try_step(pos + (end - pos).normalize() * (gap - 6.));
                }
            }
            if !advanced {
                for dir in [
                    Vec2::X,
                    Vec2::Y,
                    -Vec2::X,
                    -Vec2::Y,
                    vec2(1., 1.),
                    vec2(1., -1.),
                    vec2(-1., 1.),
                    vec2(-1., -1.),
                ] {
                    // Stay on the same lattice after moving around corners
                    // from different directions. Jump along the frontage of
                    // long buildings, including rows of adjacent warehouses.
                    let base = (pos / (5. * step)).round() * (5. * step);
                    if !try_step(base + dir * 5. * step) && id == 0 {
                        try_step(pos + dir * 2. * step);
                    }
                    if dir.x == 0. || dir.y == 0. {
                        try_step(base + dir * 35. * step);
                        try_step(base + dir * 130. * step);
                    }
                }
            }
        }
        false
    }
}

#[test]
fn routes_around_long_sheds_and_between_tightly_spaced_lots() {
    for (id, start, end) in [
        (3, [-22.407259, 10.421875], [-22., 11.]),
        (4, [-37.409943, 18.879406], [-36., 14.0075]),
    ] {
        let map = get(id);
        let [start, end] =
            [start, end].map(|p| map.nearby_ground(p.map(|v| v * map.size / 100.)).unwrap());
        let path = map.route(start, end, false);
        assert_eq!(path.last(), Some(&end));
        let mut last = start;
        for q in path {
            assert!(map.segment_open(last, q));
            last = q;
        }
    }
}
