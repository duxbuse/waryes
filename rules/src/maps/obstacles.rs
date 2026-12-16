//! Authoritative metre-scale footprints for routing and sight. Cells contain
//! offsets into a flat array, so empty countryside needs no heap allocations.
use super::*;
use glam::{Vec2, vec2};

const SIDE_BINS: usize = 800;
const CLEARANCE: f32 = 1.6;
#[derive(Clone, Copy, Debug)]
enum Kind {
    Structure(usize),
    Pine(u32, bool),
    Birch(u32),
    Fixture,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Solid {
    pub centre: Vec2,
    pub half: Vec2,
    roof: f32,
    kind: Kind,
}

impl Solid {
    fn contains(self, p: Vec2) -> bool {
        (self.centre - p).abs().cmple(self.half).all()
    }
    /// Parametric interval inside a closed rectangle. Keep parallel lines
    /// finite, including when the origin lies exactly on a wall.
    fn clip(self, p: Vec2, inv: Vec2) -> Option<(f32, f32)> {
        let d = self.centre - p;
        let a = (d - self.half) * inv;
        let b = (d + self.half) * inv;
        let enter = a.min(b).max_element().max(0.);
        let exit = a.max(b).min_element().min(1.);
        (enter <= exit).then_some((enter, exit))
    }
}

#[derive(Debug, Default)]
pub(super) struct Obstacles {
    scale: f32,
    solids: Vec<Solid>,
    starts: Vec<u32>,
    ids: Vec<u32>,
}

impl Obstacles {
    fn cell(&self, p: Vec2) -> [usize; 2] {
        p.to_array()
            .map(|x| ((x * self.scale + SIDE_BINS as f32 * 0.5) as usize).min(SIDE_BINS - 1))
    }
    fn bins(&self, b: Solid) -> impl Iterator<Item = usize> + use<> {
        let [x, z] = self.cell(b.centre - b.half);
        let [u, v] = self.cell(b.centre + b.half);
        (z..=v).flat_map(move |j| j * SIDE_BINS + x..=j * SIDE_BINS + u)
    }
    fn items(&self, x: usize, z: usize) -> impl Iterator<Item = &Solid> {
        let i = z * SIDE_BINS + x;
        self.ids[self.starts[i] as usize..self.starts[i + 1] as usize]
            .iter()
            .map(|&id| &self.solids[id as usize])
    }
    pub(super) fn read(map: &Map, index: usize) -> Self {
        let scale = map.size / 100.;
        let mut solids = Vec::new();
        let mut building = |kind, centre: Vec2, size: Vec2, h: f32| {
            solids.push(Solid {
                centre,
                half: size * 0.5 + CLEARANCE,
                roof: map.height(centre.into()) + h,
                kind,
            });
        };
        map.visit_structures(index, |id, p, size, h| {
            building(Kind::Structure(id), p.into(), size.into(), h)
        });
        for park in map.parks {
            let p = Vec2::from(park.centre(scale));
            for (i, (x, z)) in TRAIL_TREES.into_iter().enumerate() {
                building(
                    Kind::Fixture,
                    p + vec2(x, z),
                    Vec2::splat(1.),
                    10. + (i * 3 % 7) as f32,
                );
            }
            building(Kind::Fixture, p + vec2(32., -14.), vec2(26., 16.), 9.);
            building(
                Kind::Fixture,
                p + vec2(-38., -3.),
                Vec2::splat(9.),
                if park.is_national() {
                    36.
                } else if park.is_forest() {
                    26.
                } else {
                    14.
                },
            );
        }
        for r in map.reservoirs {
            map.visit_bank_trees(r, |p, h, _| building(Kind::Fixture, p, Vec2::splat(1.4), h));
            let dam = Vec2::from(r.dam(scale));
            let y = 94. * (dam.y - r.centre(scale)[1]).signum();
            building(Kind::Fixture, dam + vec2(0., y), vec2(111., 57.), 24.);
            building(
                Kind::Fixture,
                dam + vec2(33.5, y.signum() * 206.),
                vec2(24., 12.),
                6.8,
            );
            building(
                Kind::Fixture,
                dam,
                vec2(if r.metropolitan { 640. } else { 410. }, 24.),
                17.,
            );
            for side in [-1., 1.] {
                for i in 0..if r.metropolitan { 3 } else { 1 } {
                    building(
                        Kind::Fixture,
                        dam + vec2(side * (96. + i as f32 * 54.), y),
                        Vec2::splat(46.),
                        8.,
                    );
                }
            }
        }
        for stop in &map.railway().stops {
            let b = &map.buildings[stop.id];
            if b.settlement.is_city() {
                continue;
            }
            let dz = 39. * (b.pos[1] - stop.at.y).signum();
            for side in [-1., 1.] {
                for i in 0..3 {
                    let p = stop.at + vec2(side * (69. + i as f32 * 92.), dz);
                    if !map.roads.iter().any(|&e| offset(p.into(), e) <= 55.)
                        && !map
                            .secondary_roads
                            .iter()
                            .any(|&e| offset(p.into(), e) <= 49.5)
                    {
                        building(Kind::Fixture, p, vec2(71., 22.), 12.);
                    }
                    if (side < 0. && i == 0) || (side > 0. && i == 2) {
                        continue;
                    }
                    let p = stop.at + vec2(side * (75. + i as f32 * 95.), -86. * dz / 39.);
                    if !map.roads.iter().any(|&e| offset(p.into(), e) <= 60.)
                        && !map
                            .secondary_roads
                            .iter()
                            .any(|&e| offset(p.into(), e) <= 54.5)
                    {
                        building(Kind::Fixture, p, vec2(78., 48.), 17.);
                    }
                }
            }
        }
        map.visit_street_trees(index, |p, h| {
            building(Kind::Fixture, p, Vec2::splat(1.2), h)
        });
        map.visit_farm_trees(index, |p, h| {
            building(Kind::Fixture, p, Vec2::splat(1.2), h)
        });
        map.plant(|centre, key, far, birch| {
            let size = ((key >> 16) & 255) as f32 / 255.;
            let h = if birch {
                6. + 13. * size
            } else {
                13. + 20. * size
            };
            let kind = if birch {
                Kind::Birch(key)
            } else {
                Kind::Pine(key, far)
            };
            solids.push(Solid {
                centre,
                half: Vec2::splat(CLEARANCE + 0.62),
                roof: map.height(centre.into()) + h,
                kind,
            });
        });
        let mut out = Self {
            scale: SIDE_BINS as f32 / map.size,
            solids,
            starts: vec![0; SIDE_BINS * SIDE_BINS + 1],
            ids: vec![],
        };
        for &b in &out.solids {
            for i in out.bins(b) {
                out.starts[i] += 1;
            }
        }
        let mut n = 0;
        for end in &mut out.starts {
            n += *end;
            *end = n;
        }
        out.ids.resize(n as usize, 0);
        for (id, &b) in out.solids.iter().enumerate() {
            for i in out.bins(b) {
                out.starts[i] -= 1;
                out.ids[out.starts[i] as usize] = id as u32;
            }
        }
        out
    }

    pub(super) fn at(&self, p: Vec2) -> Option<Solid> {
        if self.starts.is_empty() {
            return None;
        }
        let [x, z] = self.cell(p);
        self.items(x, z).copied().find(|b| b.contains(p))
    }

    /// Traverse only cells touched by the segment, in travel order.
    pub(super) fn collision(
        &self,
        from: Point,
        to: Point,
        mut blocks: impl FnMut(Solid, f32, f32) -> bool,
    ) -> Option<(Solid, f32)> {
        if self.starts.is_empty() {
            return None;
        }
        let p = Vec2::from(from);
        let v = Vec2::from(to) - p;
        let inv = Vec2::from(
            v.to_array()
                .map(|x| if x == 0. { 1.0e20_f32 } else { x.recip() }),
        );
        let [mut x, mut z] = self.cell(p);
        let [u, w] = self.cell(to.into());
        let step = (inv / self.scale).abs();
        let edge = |i: usize, d: f32| (i + usize::from(d > 0.)) as f32 - SIDE_BINS as f32 * 0.5;
        let mut next = (vec2(edge(x, v.x), edge(z, v.y)) / self.scale - p) * inv;
        loop {
            let mut hit = None;
            let mut t = 2.;
            for &b in self.items(x, z) {
                if let Some((start, end)) = b.clip(p, inv)
                    && start < t
                    && blocks(b, start, end)
                {
                    hit = Some((b, start));
                    t = start;
                }
            }
            if hit.is_some() || (x == u && z == w) {
                return hit;
            }
            if z == w || (x != u && next.x <= next.y) {
                x = if x < u { x + 1 } else { x - 1 };
                next.x += step.x;
            } else {
                z = if z < w { z + 1 } else { z - 1 };
                next.y += step.y;
            }
        }
    }
}

impl Map {
    pub fn visit_trees(
        &self,
        lo: Vec2,
        hi: Vec2,
        detail: bool,
        mut emit: impl FnMut(Vec2, u32, bool),
    ) {
        let grid = &self.obstacles;
        if grid.starts.is_empty() {
            return;
        }
        let [x, z] = grid.cell(lo);
        let [u, w] = grid.cell(hi);
        for j in z..=w {
            for i in x..=u {
                for &b in grid.items(i, j) {
                    let p = b.centre;
                    if p.cmplt(lo).any() || p.cmpge(hi).any() || grid.cell(p) != [i, j] {
                        continue;
                    }
                    match b.kind {
                        Kind::Pine(key, far) if far || detail => emit(p, key, false),
                        Kind::Birch(key) if detail => emit(p, key, true),
                        _ => {}
                    }
                }
            }
        }
    }

    pub(super) fn obstructed(
        &self,
        a: Point,
        b: Point,
        eye: f32,
        rise: f32,
        intact: impl Fn(usize) -> bool,
    ) -> bool {
        self.obstacles
            .collision(a, b, |s, start, end| {
                if start <= 0. || end >= 1. {
                    return false;
                }
                if let Kind::Structure(i) = s.kind {
                    let centre = self.buildings[i].pos;
                    if !intact(i) || a == centre || b == centre {
                        return false;
                    }
                }
                eye + (rise * start).min(rise * end) < s.roof
            })
            .is_some()
    }
    /// A roof selects its parent garrison. Keep streets and garden trees
    /// available for ordinary orders even inside a settlement.
    pub fn structure_at(&self, p: Point) -> Option<usize> {
        let b = self.obstacles.at(p.into())?;
        if let Kind::Structure(id) = b.kind {
            Some(id)
        } else {
            None
        }
    }

    pub fn walkable(&self, p: Point) -> bool {
        self.ground(p) && self.obstacles.at(p.into()).is_none()
    }

    /// A click on a roof or tree resolves to the nearest accessible side.
    /// Never turn an order into an unintended river crossing.
    pub fn nearby_ground(&self, p: Point) -> Option<Point> {
        if !self.ground(p) {
            return None;
        }
        let Some(b) = self.obstacles.at(p.into()) else {
            return Some(p);
        };
        let v = Vec2::from(p);
        let mut best = None;
        let mut cost = f32::INFINITY;
        for r in [0.35, 2., 5., 10., 20., 40., 80., 160.] {
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let q = v + d * ((b.centre - v).dot(d) + b.half.dot(d.abs()) + r);
                let delta = v.distance_squared(q);
                if delta < cost && self.walkable(q.into()) {
                    best = Some(q.into());
                    cost = delta;
                }
            }
            if cost <= r * r {
                break;
            }
        }
        best
    }
}
