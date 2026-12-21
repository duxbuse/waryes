//! Physical roads in metres. The much wider terrain corridors support
//! bridges, but their shoulders don't confer road speed.
use super::*;
use glam::Vec2;

// Merge centimetre-scale rounding differences at portals and feeder ends.
const JOIN_TOLERANCE: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Surface {
    Highway,
    Local,
    Street,
}

impl Surface {
    fn width(self) -> f32 {
        match self {
            Self::Highway => HIGHWAY_WIDTH,
            Self::Local => LOCAL_WIDTH,
            Self::Street => STREET_WIDTH,
        }
    }
}

#[derive(Debug)]
struct Lane {
    line: [Point; 2],
    surface: Surface,
}

#[derive(Debug, Default)]
pub(super) struct Network {
    lanes: Vec<Lane>,
    nodes: Vec<Junction>,
    // Index the small set of candidate lanes under each terrain cell.
    cells: Vec<Vec<usize>>,
}

impl Network {
    pub(super) fn read(map: &Map) -> Self {
        let mut network = Self {
            cells: vec![vec![]; SIDE * SIDE],
            ..Self::default()
        };
        let mut add = |line: [Point; 2], surface: Surface| {
            let [a, b] = line.map(Vec2::from);
            let radius = Vec2::splat(surface.width() * 0.5);
            let (lo, _) = map.cell((a.min(b) - radius).into());
            let (hi, _) = map.cell((a.max(b) + radius).into());
            for row in lo / SIDE..=hi / SIDE {
                for col in lo % SIDE..=hi % SIDE {
                    network.cells[row * SIDE + col].push(network.lanes.len());
                }
            }
            network.lanes.push(Lane { line, surface });
        };
        for &line in &map.roads {
            add(line, Surface::Highway);
        }
        for &line in &map.secondary_roads {
            add(line, Surface::Local);
        }
        if let Some(index) = map.index {
            let districts = map.districts(index);
            let metres = |p: Vec2| (p * (map.size / 100.)).to_array();
            for id in 0..map.buildings.len() {
                let layout = districts.layout(id);
                add(layout.cross.map(metres), Surface::Street);
                for pair in layout.avenue.windows(2) {
                    add([metres(pair[0]), metres(pair[1])], Surface::Street);
                }
            }
        }
        network.connect(map);
        network
    }
}

impl Map {
    fn pavement(&self, p: Point) -> Option<&Lane> {
        let network = &self.graph.network;
        network.cells[self.cell(p).0]
            .iter()
            .map(|&i| &network.lanes[i])
            .find(|lane| {
                offset(p, lane.line) <= lane.surface.width() * 0.5
                    && (lane.surface == Surface::Highway || self.shore(p) >= 0.)
            })
    }

    /// True on the physical pavement, including through-streets in towns.
    pub fn paved(&self, p: Point) -> bool {
        self.pavement(p).is_some()
    }

    pub fn highway(&self, p: Point) -> bool {
        self.pavement(p)
            .is_some_and(|lane| lane.surface == Surface::Highway)
    }
}

#[derive(Debug)]
struct Junction {
    pos: Point,
    links: Vec<usize>,
}

impl Network {
    fn junction(&mut self, pos: Point) -> usize {
        // The same portal can be authored in metres and in map units.
        if let Some(i) = self
            .nodes
            .iter()
            .position(|n| length(n.pos, pos) < JOIN_TOLERANCE)
        {
            return i;
        }
        self.nodes.push(Junction { pos, links: vec![] });
        self.nodes.len() - 1
    }

    fn connect(&mut self, map: &Map) {
        // A turn can sit in the middle of both roads. Insert the junction
        // in both runs, including T junctions where a feeder meets a highway.
        let mut cuts = Vec::new();
        for i in 0..self.lanes.len() {
            let [a, b] = self.lanes[i].line;
            cuts.push(vec![self.junction(a), self.junction(b)]);
            let start = Vec2::from(a);
            let ab = Vec2::from(b) - start;
            for j in 0..i {
                let [c, d] = self.lanes[j].line.map(Vec2::from);
                let cd = d - c;
                let det = ab.perp_dot(cd);
                if det == 0. {
                    continue;
                }
                let t = (c - start).perp_dot(cd) / det;
                let u = (c - start).perp_dot(ab) / det;
                let within = |fraction: f32, delta: Vec2| {
                    (fraction - fraction.clamp(0., 1.)).abs() * delta.length() <= JOIN_TOLERANCE
                };
                if !within(t, ab) || !within(u, cd) {
                    continue;
                }
                let id = self.junction((start + t * ab).into());
                cuts[i].push(id);
                cuts[j].push(id);
            }
        }
        for (lane, mut ids) in self.lanes.iter().zip(cuts) {
            ids.sort_by_key(|&i| length(self.nodes[i].pos, lane.line[0]).to_bits());
            ids.dedup();
            for pair in ids.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if map.segment_open(self.nodes[a].pos, self.nodes[b].pos) {
                    self.nodes[a].links.push(b);
                    self.nodes[b].links.push(a);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Approach {
    cost: f32,
    point: Point,
}

impl Map {
    /// Estimate time in equivalent metres of road travel. Check the actual
    /// path after local detours, including the terrain between waypoints.
    pub(crate) fn travel_cost(&self, mut a: Point, path: &[Point], field_cost: f32) -> f32 {
        if path.is_empty() {
            return f32::INFINITY;
        }
        let mut cost = 0.;
        for &b in path {
            let distance = length(a, b);
            let steps = (distance / LOCAL_WIDTH).ceil().max(1.) as usize;
            let on_road = (0..steps)
                .filter(|&i| self.paved(interpolate(a, b, (i as f32 + 0.5) / steps as f32)))
                .count();
            cost +=
                distance * (on_road as f32 + (steps - on_road) as f32 * field_cost) / steps as f32;
            a = b;
        }
        cost
    }

    pub(super) fn road_path(
        &self,
        from: Point,
        to: Point,
        field_cost: f32,
        mut best: f32,
    ) -> Vec<Point> {
        let nodes = &self.graph.network.nodes;
        let mut entry = vec![
            Approach {
                cost: f32::INFINITY,
                point: from
            };
            nodes.len()
        ];
        let mut exit = vec![
            Approach {
                cost: f32::INFINITY,
                point: to
            };
            nodes.len()
        ];
        let mut path = vec![];
        // Join and leave mid-block, even if both points project onto the
        // same block. Only consider approaches that could beat the current trip.
        for (a, node) in nodes.iter().enumerate() {
            for &b in node.links.iter().filter(|&&b| b > a) {
                let line = [node.pos, nodes[b].pos];
                let approach = |p, goal, costs: &mut [Approach]| {
                    let q = project(p, line);
                    let cost = length(p, q) * field_cost;
                    if cost + length(q, goal) >= best || !self.ground_segment(p, q) {
                        return None;
                    }
                    for i in [a, b] {
                        let total = cost + length(q, nodes[i].pos);
                        if total < costs[i].cost {
                            costs[i] = Approach {
                                cost: total,
                                point: q,
                            };
                        }
                    }
                    Some((cost, q))
                };
                if let (Some((start, p)), Some((end, q))) = (
                    approach(from, to, &mut entry),
                    approach(to, from, &mut exit),
                ) {
                    let cost = start + length(p, q) + end;
                    if cost < best {
                        best = cost;
                        path = vec![to, q, p];
                    }
                }
            }
        }
        // Multi-source Dijkstra. Nonnegative floats sort by their bits.
        let mut open = BinaryHeap::new();
        let mut via = vec![None; nodes.len()];
        for (i, &Approach { cost, .. }) in entry.iter().enumerate() {
            if cost < best {
                open.push(Reverse((cost.to_bits(), i)));
            }
        }
        while let Some(Reverse((bits, i))) = open.pop() {
            let cost = f32::from_bits(bits);
            if cost >= best {
                break;
            }
            if cost > entry[i].cost {
                continue;
            }
            if cost + exit[i].cost < best {
                best = cost + exit[i].cost;
                path = vec![to, exit[i].point, nodes[i].pos];
                let mut j = i;
                while let Some(prev) = via[j] {
                    j = prev;
                    path.push(nodes[j].pos);
                }
                path.push(entry[j].point);
            }
            for &j in &nodes[i].links {
                let next = cost + length(nodes[i].pos, nodes[j].pos);
                if next < entry[j].cost {
                    entry[j].cost = next;
                    via[j] = Some(i);
                    open.push(Reverse((next.to_bits(), j)));
                }
            }
        }
        path.dedup_by(|a, b| length(*a, *b) < JOIN_TOLERANCE);
        if path.len() > 1 && length(*path.last().unwrap(), from) < JOIN_TOLERANCE {
            path.pop();
        }
        path.reverse();
        path
    }
}
