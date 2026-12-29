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
    // Planted by scenery features (streets, farms, trails and banks).
    Tree,
    Fixture,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Solid {
    pub centre: Vec2,
    pub half: Vec2,
    roof: f32,
    height: f32,
    kind: Kind,
}

impl Solid {
    // Sight grazes foliage beyond the square used for pathfinding. A circle
    // keeps the width independent of the viewing angle. Both the spatial
    // index and the exact test scale with the same tree when a map resizes.
    fn foliage_radius(&self) -> Option<f32> {
        match self.kind {
            Kind::Pine(..) | Kind::Birch(_) | Kind::Tree => Some(1.8 * self.half.x),
            _ => None,
        }
    }

    // A steep downward angle leaves half the building height in shadow.
    // The narrower, porous crown of a tree casts a much shorter shadow.
    fn shadow_length(self) -> f32 {
        match self.kind {
            Kind::Structure(_) => (0.5 * self.height).min(20.),
            Kind::Fixture => 0.,
            _ => 0.2 * self.height,
        }
    }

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

#[derive(Clone, Copy, Debug, Default)]
struct Roof {
    centre: Point,
    size: Point,
    town: usize,
    base: f32,
    top: f32,
}

#[derive(Debug, Default)]
pub(super) struct Obstacles {
    scale: f32,
    wall_clearance: f32,
    solids: Vec<Solid>,
    roofs: Vec<Roof>,
    ceiling: f32,
    // The last roofs belong to standalone facilities outside the districts.
    facilities: Vec<&'static str>,
    starts: Vec<u32>,
    ids: Vec<u32>,
}

impl Obstacles {
    pub(super) fn resize(&mut self, factor: f32) {
        self.scale /= factor;
        self.wall_clearance *= factor;
        self.ceiling *= factor;
        for roof in &mut self.roofs {
            roof.centre = roof.centre.map(|v| v * factor);
            roof.size = roof.size.map(|v| v * factor);
            roof.base *= factor;
            roof.top *= factor;
        }
        for s in &mut self.solids {
            s.centre *= factor;
            s.half *= factor;
            s.roof *= factor;
            s.height *= factor;
        }
    }
    fn cell(&self, p: Vec2) -> [usize; 2] {
        p.to_array()
            .map(|x| ((x * self.scale + SIDE_BINS as f32 * 0.5) as usize).min(SIDE_BINS - 1))
    }
    fn bins(&self, b: Solid) -> impl Iterator<Item = usize> + use<> {
        // Include possible shadows in the broad phase only. Airborne
        // queries then need just the destination cell, with no duplicate trees.
        let half = b.foliage_radius().map_or(b.half, Vec2::splat) + b.shadow_length();
        let [x, z] = self.cell(b.centre - half);
        let [u, v] = self.cell(b.centre + half);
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
                height: h,
                kind,
            });
        };
        // Preserve the landmark IDs used by the atlas. Each other roof gets
        // an independent garrison and integrity slot, even within one town.
        let mut roofs = vec![Roof::default(); map.buildings.len()];
        // Rendered walls span the lowest and highest corners on a slope.
        // Keep this separate from movement clearance and combat sight.
        let roof = |town, centre: Point, size: Point, height| {
            let mut base = map.height(centre);
            let mut top = base;
            for x in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    let y = map.height([centre[0] + x * size[0], centre[1] + z * size[1]]);
                    base = base.min(y);
                    top = top.max(y);
                }
            }
            Roof {
                centre,
                size,
                town,
                base,
                top: top + height,
            }
        };
        map.visit_structures(index, |town, p, size, h| {
            let site = roof(town, p, size, h);
            let id = if map.buildings[town].pos == p {
                roofs[town] = site;
                town
            } else {
                roofs.push(site);
                roofs.len() - 1
            };
            building(Kind::Structure(id), p.into(), size.into(), h)
        });
        for park in map.parks {
            let p = Vec2::from(park.centre(scale));
            for (i, (x, z)) in TRAIL_TREES.into_iter().enumerate() {
                building(
                    Kind::Tree,
                    p + vec2(x, z),
                    Vec2::splat(1.),
                    10. + (i * 3 % 7) as f32,
                );
            }
        }
        for r in map.reservoirs {
            map.visit_bank_trees(r, |p, h, _| building(Kind::Tree, p, Vec2::splat(1.4), h));
            let dam = Vec2::from(r.dam(scale));
            let y = 94. * (dam.y - r.centre(scale)[1]).signum();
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
        let mut facilities = Vec::new();
        map.visit_facilities(|name, centre, size, h| {
            let town = map
                .buildings
                .iter()
                .enumerate()
                .min_by_key(|(_, b)| centre.distance_squared(b.pos.into()).to_bits())
                .unwrap()
                .0;
            let id = roofs.len();
            roofs.push(roof(town, centre.into(), size.into(), h));
            facilities.push(name);
            building(Kind::Structure(id), centre, size, h);
        });
        map.visit_street_trees(index, |p, h| building(Kind::Tree, p, Vec2::splat(1.2), h));
        map.visit_farm_trees(index, |p, h| building(Kind::Tree, p, Vec2::splat(1.2), h));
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
                height: h,
                kind,
            });
        });
        Self {
            scale: SIDE_BINS as f32 / map.size,
            wall_clearance: CLEARANCE,
            solids,
            ceiling: roofs.iter().map(|r| r.top).fold(0., f32::max),
            roofs,
            facilities,
            ..Self::default()
        }
        .indexed()
    }

    fn indexed(mut self) -> Self {
        self.starts = vec![0; SIDE_BINS * SIDE_BINS + 1];
        for &b in &self.solids {
            for i in self.bins(b) {
                self.starts[i] += 1;
            }
        }
        let mut n = 0;
        for end in &mut self.starts {
            n += *end;
            *end = n;
        }
        self.ids.resize(n as usize, 0);
        for (id, &b) in self.solids.iter().enumerate() {
            for i in self.bins(b) {
                self.starts[i] -= 1;
                self.ids[self.starts[i] as usize] = id as u32;
            }
        }
        self
    }

    pub(super) fn at(&self, map: &Map, p: Vec2) -> Option<Solid> {
        if self.starts.is_empty() {
            return None;
        }
        let [x, z] = self.cell(p);
        self.items(x, z)
            .copied()
            .find(|b| b.contains(p) && map.standing(b))
    }

    pub(super) fn collision(&self, map: &Map, from: Point, to: Point) -> Option<(Solid, f32)> {
        self.trace(from, to, |solid, p, inv, _| {
            solid
                .clip(p, inv)
                .filter(|_| map.standing(solid))
                .map(|(start, _)| start)
        })
    }

    /// Traverse only cells touched by the segment, in travel order.
    fn trace<'a>(
        &'a self,
        from: Point,
        to: Point,
        mut contact: impl FnMut(&'a Solid, Vec2, Vec2, f32) -> Option<f32>,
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
            let last = x == u && z == w;
            let step_x = z == w || (x != u && next.x <= next.y);
            let cell_exit = if last {
                1.
            } else if step_x {
                next.x
            } else {
                next.y
            };
            let mut hit = None;
            let mut t = 2.;
            for b in self.items(x, z) {
                if let Some(start) = contact(b, p, inv, cell_exit)
                    && start < t
                {
                    hit = Some((*b, start));
                    t = start;
                }
            }
            if hit.is_some() || last {
                return hit;
            }
            if step_x {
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
    /// Warehouse offsets and frontages in scenery metres. Alternate bulk
    /// depots, workshops and smaller stores along the two service lanes.
    /// Each wing keeps fifteen destructible buildings in three rows.
    pub fn gate_sheds(&self, gate: Point, wing: f32, row: i32) -> &'static [(f32, f32)] {
        const PLANS: [[&[(f32, f32)]; 3]; 2] = [
            [
                &[(92., 72.), (287., 144.), (481., 118.), (680., 74.)],
                &[
                    (112., 44.),
                    (238., 56.),
                    (372., 83.),
                    (523., 54.),
                    (693., 50.),
                ],
                &[
                    (85., 55.),
                    (233., 49.),
                    (315., 44.),
                    (424., 88.),
                    (523., 51.),
                    (661., 38.),
                ],
            ],
            [
                &[(111., 47.), (252., 71.), (443., 195.), (684., 80.)],
                &[
                    (81., 45.),
                    (272., 115.),
                    (413., 59.),
                    (516., 48.),
                    (665., 63.),
                ],
                &[
                    (104., 65.),
                    (226., 36.),
                    (321., 73.),
                    (411., 43.),
                    (520., 51.),
                    (691., 42.),
                ],
            ],
        ];
        let key = noise::pattern(glam::ivec2(
            (gate[1] * 100. / self.size).round() as i32
                + self.index.unwrap_or_default() as i32 * 137,
            gate[0].signum() as i32 * 3 + wing as i32,
        ));
        let run = (key % 3 + row as u32 * (1 + (key >> 3) % 2)) % 3;
        PLANS[((key >> (8 + row)) & 1) as usize][run as usize]
    }

    fn standing(&self, solid: &Solid) -> bool {
        solid.foliage_radius().is_none() || !self.cleared(solid.centre.into())
    }

    fn visit_facilities(&self, mut emit: impl FnMut(&'static str, Vec2, Vec2, f32)) {
        let scale = self.size / 100.;
        for park in self.parks {
            let p = Vec2::from(park.centre(scale));
            let height = if park.is_national() {
                36.
            } else if park.is_forest() {
                26.
            } else {
                14.
            };
            emit("Park lodge", p + vec2(32., -14.), vec2(26., 16.), 9.);
            emit("Lookout", p + vec2(-38., -3.), Vec2::splat(9.), height);
        }
        for r in self.reservoirs {
            let dam = Vec2::from(r.dam(scale));
            let dir = (dam.y - r.centre(scale)[1]).signum();
            emit(
                "Dam control room",
                dam + vec2(0., 12. * dir),
                vec2(65., 19.),
                29.,
            );
            emit(
                "Pumping hall",
                dam + vec2(0., 94. * dir),
                vec2(111., 57.),
                24.,
            );
            emit(
                "Pump house",
                dam + vec2(33.5, dir * 206.),
                vec2(24., 12.),
                6.8,
            );
        }
        for stop in &self.railway().stops {
            let b = &self.buildings[stop.id];
            if b.settlement.is_city() {
                continue;
            }
            let dz = 39. * (b.pos[1] - stop.at.y).signum();
            for side in [-1., 1.] {
                for i in 0..3 {
                    let p = stop.at + vec2(side * (69. + i as f32 * 92.), dz);
                    if !self.roads.iter().any(|&e| offset(p.into(), e) <= 55.)
                        && !self
                            .secondary_roads
                            .iter()
                            .any(|&e| offset(p.into(), e) <= 49.5)
                    {
                        emit("Goods shed", p, vec2(71., 22.), 12.);
                    }
                    if (side < 0. && i == 0) || (side > 0. && i == 2) {
                        continue;
                    }
                    let p = stop.at + vec2(side * (75. + i as f32 * 95.), -86. * dz / 39.);
                    if !self.roads.iter().any(|&e| offset(p.into(), e) <= 60.)
                        && !self
                            .secondary_roads
                            .iter()
                            .any(|&e| offset(p.into(), e) <= 54.5)
                    {
                        emit("Freight yard", p, vec2(78., 48.), 17.);
                    }
                }
            }
        }
        for &gate in self.entries.iter().flatten() {
            let origin = Vec2::from(gate);
            let side = origin.x.signum();
            for dir in [-1., 1.] {
                emit(
                    "Gatehouse",
                    origin + vec2(side * 74., GATEHOUSE_OFFSET * dir),
                    vec2(13., 12.),
                    22.,
                );

                for row in 0..3 {
                    let z = dir * (row as f32 * 124. + 159.);
                    for &(x, width) in self.gate_sheds(gate, dir, row) {
                        emit(
                            "Supply warehouse",
                            origin + vec2(x * side, z),
                            vec2(width + 2., 56.),
                            19.,
                        );
                    }
                }
            }
        }
        let factor = self.size / PLAYABLE_SIZE as f32;
        for site in self.landmarks() {
            emit(
                site.name,
                Vec2::from(site.centre) * factor,
                Vec2::from(site.size) * factor,
                site.height * factor,
            );
        }
    }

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
                    if self.cleared(p.into()) {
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

    /// Trace a short distance back towards the aircraft. Roofs cast a
    /// rectangular shadow, crowns a rounded one. Overlapping crowns can
    /// obscure the ground completely.
    pub fn air_sight(&self, from: Point, to: Point, intact: impl Fn(usize) -> bool) -> AirSight {
        let p = Vec2::from(to);
        let ray = Vec2::from(from) - p;
        let d2 = ray.length_squared();
        let distant = d2 > OVERHEAD_COVER_RANGE.powi(2);
        if distant && self.cover(to) > WOODLAND_THRESHOLD {
            return AirSight::Blocked;
        }
        let grid = &self.obstacles;
        if grid.starts.is_empty() {
            return AirSight::Clear;
        }
        let [x, z] = grid.cell(p);
        let mut crowns = 0;
        for &b in grid.items(x, z) {
            let reach = b.shadow_length();
            let delta = b.centre - p;
            if let Kind::Structure(id) = b.kind {
                if delta.abs().cmpgt(b.half + reach).any() || !intact(id) {
                    continue;
                }
                if b.contains(p) {
                    if distant {
                        return AirSight::Blocked;
                    }
                    continue;
                }
                let inv = Vec2::from(
                    ray.to_array()
                        .map(|x| if x == 0. { 1e20 } else { x.recip() }),
                );
                if let Some((enter, _)) = b.clip(p, inv)
                    && enter * enter * d2 <= reach * reach
                {
                    return AirSight::Blocked;
                }
            } else if let Some(radius) = b.foliage_radius() {
                if delta.length_squared() > (radius + reach).powi(2) || !self.standing(&b) {
                    continue;
                }
                let length = d2.sqrt();
                let axis = ray / length.max(f32::EPSILON);
                let along = delta.dot(axis).clamp(0., reach.min(length));
                if (delta - axis * along).length_squared() <= radius * radius {
                    crowns += 1;
                    if crowns > AIR_TREE_LIMIT {
                        return AirSight::Blocked;
                    }
                }
            }
        }
        if crowns == 0 {
            AirSight::Clear
        } else {
            AirSight::Partial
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
        // A trunk spans multiple bins but always refers to the same solid.
        let mut trees = [None; WOODLAND_TREE_LIMIT];
        let mut count = 0;
        let ray = Vec2::from(b) - Vec2::from(a);
        let length_sq = ray.length_squared();
        if length_sq == 0. {
            return false;
        }
        let inv_length_sq = length_sq.recip();
        self.obstacles
            .trace(a, b, |s, p, inv, _| {
                let foliage = s.foliage_radius();
                let (start, end) = if let Some(radius) = foliage {
                    // Project onto the line and clip the chord to the segment.
                    let offset = s.centre - p;
                    let t = offset.dot(ray) * inv_length_sq;
                    if !(0. ..1.).contains(&t) {
                        return None;
                    }
                    let chord_sq = radius * radius - (offset - t * ray).length_squared();
                    if chord_sq < 0. {
                        return None;
                    }
                    let half = (chord_sq * inv_length_sq).sqrt();
                    (t - half, t + half)
                } else {
                    s.clip(p, inv)?
                };
                if start <= 0. || end >= 1. || eye + (rise * start).min(rise * end) >= s.roof {
                    return None;
                }
                if let Kind::Structure(i) = s.kind
                    && !intact(i)
                {
                    return None;
                }
                if foliage.is_some() {
                    if !self.standing(s) {
                        return None;
                    }
                    if trees[..count]
                        .iter()
                        .flatten()
                        .any(|seen| std::ptr::eq(*seen, s))
                    {
                        return None;
                    }
                    if count >= WOODLAND_TREE_LIMIT
                        || (count >= OPEN_TREE_LIMIT && self.cover(a) <= WOODLAND_THRESHOLD)
                    {
                        return Some(start);
                    }
                    trees[count] = Some(s);
                    count += 1;
                    return None;
                }
                Some(start)
            })
            .is_some()
    }
    pub fn site_count(&self) -> usize {
        self.obstacles.roofs.len().max(self.buildings.len())
    }
    pub fn facility_name(&self, id: usize) -> Option<&'static str> {
        let grid = &self.obstacles;
        let first = grid.roofs.len() - grid.facilities.len();
        grid.facilities.get(id.checked_sub(first)?).copied()
    }
    pub fn roof(&self, id: usize) -> Option<(Point, Point, usize)> {
        self.obstacles
            .roofs
            .get(id)
            .map(|r| (r.centre, r.size, r.town))
            .or_else(|| self.buildings.get(id).map(|b| (b.pos, b.size, id)))
    }

    /// World elevations at the base and top of the rendered structure.
    pub fn roof_elevations(&self, id: usize) -> Option<[f32; 2]> {
        self.obstacles.roofs.get(id).map(|r| [r.base, r.top])
    }

    /// Pick the wall or roof between the camera and a ground point. The
    /// horizontal offset is measured towards the camera per metre of rise.
    pub fn structure_above(
        &self,
        ground: Point,
        offset: Point,
        intact: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let grid = &self.obstacles;
        let rise = grid.ceiling - self.height(ground);
        if rise <= 0. {
            return None;
        }
        let from = Vec2::from(ground) + Vec2::from(offset) * rise;
        let (hit, _) = grid.trace(from.into(), ground, |s, p, inv, cell_exit| {
            let Kind::Structure(id) = s.kind else {
                return None;
            };
            let r = grid.roofs.get(id)?;
            let walls = Solid {
                half: Vec2::from(r.size) * 0.5,
                ..*s
            };
            let (start, end) = walls.clip(p, inv)?;
            let enter = start.max((grid.ceiling - r.top) / rise);
            // A tall building can be indexed several cells early for its
            // shadow. Only accept a hit once the ray reaches its cell.
            let exit = end.min((grid.ceiling - r.base) / rise).min(cell_exit);
            (enter <= exit && intact(id)).then_some(enter)
        })?;
        match hit.kind {
            Kind::Structure(id) => Some(id),
            _ => None,
        }
    }

    /// Extra movement clearance per side, in the same metres as the roof.
    pub(crate) fn wall_clearance(&self) -> f32 {
        self.obstacles.wall_clearance
    }

    /// Standing trunk centres within the radius, with their square collision
    /// half-widths. A crown can span many bins, so count only its centre bin.
    pub(crate) fn nearby_trunks(&self, p: Point, radius: f32) -> Vec<(Point, f32)> {
        let grid = &self.obstacles;
        let mut trunks = Vec::new();
        if grid.starts.is_empty() {
            return trunks;
        }
        let origin = Vec2::from(p);
        let [left, top] = grid.cell(origin - radius);
        let [right, bottom] = grid.cell(origin + radius);
        for z in top..=bottom {
            for x in left..=right {
                for tree in grid.items(x, z) {
                    if tree.foliage_radius().is_some()
                        && tree.centre.distance_squared(origin) <= radius * radius
                        && grid.cell(tree.centre) == [x, z]
                        && self.standing(tree)
                    {
                        trunks.push((tree.centre.into(), tree.half.x));
                    }
                }
            }
        }
        trunks
    }

    /// Broad phase for an impact. A large roof can occupy several cells.
    pub(crate) fn structures_near(&self, p: Point, radius: f32) -> Vec<usize> {
        let grid = &self.obstacles;
        if grid.starts.is_empty() {
            return (0..self.site_count()).collect();
        }
        let [left, top] = grid.cell(Vec2::from(p) - radius);
        let [right, bottom] = grid.cell(Vec2::from(p) + radius);
        let mut sites = Vec::new();
        for z in top..=bottom {
            for x in left..=right {
                for b in grid.items(x, z) {
                    if let Kind::Structure(id) = b.kind {
                        sites.push(id);
                    }
                }
            }
        }
        sites.sort_unstable();
        sites.dedup();
        sites
    }

    /// A roof selects its own garrison. Keep streets and garden trees
    /// available for ordinary orders even inside a settlement.
    pub fn structure_at(&self, p: Point) -> Option<usize> {
        let b = self.obstacles.at(self, p.into())?;
        if let Kind::Structure(id) = b.kind {
            Some(id)
        } else {
            None
        }
    }

    pub fn walkable(&self, p: Point) -> bool {
        self.ground(p) && self.obstacles.at(self, p.into()).is_none()
    }

    /// A click on a roof or tree resolves to the nearest accessible side.
    /// Never turn an order into an unintended river crossing.
    pub fn nearby_ground(&self, p: Point) -> Option<Point> {
        if !self.ground(p) {
            return None;
        }
        let Some(b) = self.obstacles.at(self, p.into()) else {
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

#[cfg(test)]
mod tests {
    use super::*;

    // A level strip with woodland to the east. The tree at x=0 spans
    // two spatial bins, and neighbours can be stored in either order.
    fn strip(items: &[(f32, Kind)]) -> Map {
        let mut map = Map::read(
            &atlas::Plate {
                size: 20_000,
                ..atlas::PLATES[0]
            },
            None,
        );
        for (i, sample) in map.atlas_mut().samples.iter_mut().enumerate() {
            *sample = Sample {
                cover: if i % SIDE > SIDE / 2 { 1. } else { 0. },
                ..Sample::default()
            };
        }
        map.atlas_mut().skyline = sight::Skyline::default();
        let solids = items
            .iter()
            .map(|&(x, kind)| Solid {
                centre: vec2(x, 10.),
                half: Vec2::ONE,
                roof: 8.,
                height: 8.,
                kind,
            })
            .collect();
        map.atlas_mut().obstacles = Obstacles {
            scale: SIDE_BINS as f32 / map.size,
            solids,
            ..Obstacles::default()
        }
        .indexed();
        map
    }

    #[test]
    fn nearby_trunks_include_planted_trees_once_and_skip_cleared_ground() {
        let mut map = strip(&[
            (0., Kind::Pine(1, false)),
            (6., Kind::Birch(2)),
            (-10., Kind::Tree),
            (2., Kind::Fixture),
            (4., Kind::Structure(0)),
            (11., Kind::Tree),
        ]);
        let mut trunks = map.nearby_trunks([0., 10.], 10.);
        trunks.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        assert_eq!(
            trunks,
            [([-10., 10.], 1.), ([0., 10.], 1.), ([6., 10.], 1.)]
        );
        let mut terrain = Terrain::default();
        terrain.dig([0., 10.], 8., [true, true]);
        map.damage = terrain.map_for(0, 0).damage.clone();
        assert_eq!(map.nearby_trunks([0., 10.], 10.), [([-10., 10.], 1.)]);
    }

    #[test]
    fn wall_clearance_matches_the_playable_collision_box() {
        let map = get(0);
        let wall = map
            .obstacles
            .solids
            .iter()
            .find(|b| matches!(b.kind, Kind::Structure(0)))
            .unwrap();
        let (_, size, _) = map.roof(0).unwrap();
        let expanded = Vec2::from(size) * 0.5 + map.wall_clearance();
        assert!(expanded.abs_diff_eq(wall.half, 0.0001));
    }

    #[test]
    fn roof_picking_prefers_the_nearer_wall_even_in_a_tower_shadow() {
        let mut m = strip(&[]);
        let mut grid = Obstacles {
            scale: SIDE_BINS as f32 / m.size,
            ceiling: 80.,
            ..Default::default()
        };
        for (x, top) in [(8., 80.), (11., 16.)] {
            let centre = vec2(x, 10.);
            grid.solids.push(Solid {
                centre,
                half: Vec2::ONE,
                height: top,
                roof: top,
                kind: Kind::Structure(grid.roofs.len()),
            });
            grid.roofs.push(Roof {
                centre: centre.into(),
                size: [2.; 2],
                town: 0,
                base: 0.,
                top,
            });
        }
        m.atlas_mut().obstacles = grid.indexed();
        assert_eq!(m.structure_above([0., 10.], [0.75, 0.], |_| true), Some(1));
        assert_eq!(
            m.structure_above([0., 10.], [0.75, 0.], |i| i == 0),
            Some(0)
        );
    }

    #[test]
    fn aerial_tree_shadows_are_short_and_one_crown_only_reduces_range() {
        // In the next spatial cell, 2 m past a crown on flat grass.
        let target = [-2., 10.];
        let lone = strip(&[(0., Kind::Pine(1, true))]);
        let pair = strip(&[(0., Kind::Pine(1, true)), (1., Kind::Birch(1))]);
        let visible =
            |m: &Map, from, to| m.ground_visible_from(Lookout::Airborne, from, to, 1000., |_| true);
        assert!(visible(&lone, [648., 10.], target));
        assert!(!visible(&lone, [649., 10.], target));
        assert!(visible(&lone, [-900., 10.], target));
        assert!(visible(&lone, [900., 10.], [-5., 10.]));
        assert!(!visible(&pair, [50., 10.], target));
        assert!(visible(&pair, [50., 10.], [-5., 10.]));
    }

    #[test]
    fn a_roof_shadow_follows_the_observer_and_ends_just_past_the_far_wall() {
        let m = get(0);
        let ([x, z], [w, _], _) = m.roof(0).unwrap();
        let east = [x + 255., z];
        let west = [x - 255., z];
        let near = [x - w / 2. - 2., z];
        let far = [x - w / 2. - 28., z];
        assert!(m.walkable(near) && m.walkable(far));
        let seen = |from, to| m.ground_visible_from(Lookout::Airborne, from, to, 1000., |_| true);
        assert!(!seen(east, near));
        assert!(seen(east, far));
        assert!(seen(west, near));
        assert!(m.ground_visible_from(Lookout::Airborne, east, near, 1000., |id| id != 0));
        assert!(!seen([x + 50., z], near));
        assert!(seen([x + 50., z], [x, z]));
    }

    #[test]
    fn two_trees_screen_the_squad_looking_out_of_the_woods() {
        let map = strip(&[(0., Kind::Pine(1, true)), (10., Kind::Birch(2))]);
        let field = [-100., 10.];
        let woods = [100., 10.];
        assert!(
            map.clear_sight(field, [5., 10.]),
            "one tree spanning multiple bins"
        );
        assert!(!map.clear_sight(field, woods));
        assert!(map.clear_sight(woods, field));
        assert!(map.obstacles.collision(&map, field, woods).is_some());
    }

    #[test]
    fn terrain_destruction_allows_squads_to_fire_over_a_deep_crater_rim() {
        let mut map = strip(&[]);
        let mut terrain = Terrain::default();
        let pos = [0., 10.];
        terrain.dig(pos, Crater::MAX_RADIUS, [true, false]);
        map.damage = terrain.map_for(0, 0).damage.clone();
        assert!(map.infantry_cover(pos));
        assert!(map.clear_sight(pos, [1200., 10.]));
        assert!(map.clear_sight([1200., 10.], pos));
    }

    #[test]
    fn terrain_destruction_opens_sight_and_movement_through_felled_trees() {
        let mut map = strip(&[
            (0., Kind::Pine(1, true)),
            (10., Kind::Birch(2)),
            (13., Kind::Fixture),
        ]);
        let from = [-100., 10.];
        let to = [100., 10.];
        assert!(!map.clear_sight(from, to));
        assert!(!map.segment_open(from, [11., 10.]));
        let mut terrain = Terrain::default();
        terrain.dig([5., 10.], 12., [true, false]);
        map.damage = terrain.map_for(0, 0).damage.clone();
        assert!(map.clear_sight(from, [11., 10.]));
        assert!(map.segment_open(from, [11., 10.]));
        assert!(!map.segment_open(from, to), "the fixture is still solid");
    }

    #[test]
    fn foliage_crosses_bin_edges_without_widening_the_trunk() {
        // Just across the z=0 bin edge, out of reach of the trunk box.
        let mut map = strip(&[(3., Kind::Pine(0, false)), (23., Kind::Tree)]);
        for tree in &mut map.atlas_mut().obstacles.solids {
            tree.centre.y = 1.25;
        }
        map.atlas_mut().obstacles = std::mem::take(&mut map.atlas_mut().obstacles).indexed();
        let from = [-50., -0.25];
        let to = [50., -0.25];
        assert!(
            !map.clear_sight(from, to),
            "both trees are 1.5 m off the sightline"
        );
        assert!(map.clear_sight(to, from), "the woodland side sees past two");
        assert!(
            map.clear_sight([-50., -0.75], [50., -0.75]),
            "a 2 m gap stays clear"
        );
        assert!(map.obstacles.collision(&map, from, to).is_none());
    }

    #[test]
    fn a_third_intervening_tree_blocks_even_from_woodland() {
        // A planted tree and two distinct pines with the same visual seed.
        let map = strip(&[
            (0., Kind::Tree),
            (10., Kind::Pine(7, true)),
            (20., Kind::Pine(7, true)),
        ]);
        let woods = [100., 10.];
        let field = [-100., 10.];
        assert!(!map.clear_sight(woods, field));
        assert!(map.clear_sight(woods, [0., 10.]), "endpoint is exempt");
        assert!(
            !map.obstructed(woods, field, 9., 0., |_| true),
            "clear above the canopy"
        );
        assert!(
            !map.clear_sight(field, [15., 10.]),
            "the planted tree counts"
        );
    }

    #[test]
    fn trees_do_not_relax_ordinary_obstructions() {
        let map = strip(&[
            (0., Kind::Fixture),
            (30., Kind::Pine(5, false)),
            (50., Kind::Structure(0)),
        ]);
        let woods = [100., 10.];
        assert!(!map.clear_sight(woods, [5., 10.]));
        assert!(map.clear_sight_with(woods, [5., 10.], |_| false));
        assert!(!map.clear_sight_with(woods, [-100., 10.], |_| false));
    }
}
