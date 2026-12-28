//! Surveyed crop strips and their farmyards. Farm buildings sit on a
//! reserved headland cut from a real parcel, outside its cultivated area.
//! Farmstead footprints are in metres. Fields follow district coordinates.
use super::*;

pub struct Farmland {
    pub plots: Vec<Field>,
    pub homes: Vec<Vec2>,
    pub yards: Vec<Farmyard>,
}

#[derive(Clone, Copy, Debug)]
pub struct Farmyard {
    pub centre: Vec2,
    pub gate: Vec2,
    pub verge: Vec2,
    pub variant: usize,
    pub scale: f32,
    pub crop: Settlement,
}

impl Farmyard {
    pub fn at(&self, x: f32, z: f32) -> Vec2 {
        let sx = if self.variant & 1 == 0 { 1. } else { -1. };
        let sz = if self.variant & 2 == 0 { 1. } else { -1. };
        self.centre + vec2(x * sx, z * sz) * self.scale
    }

    /// Dwelling, barn and machinery shed, in metres.
    pub fn buildings(&self) -> [Plot; 3] {
        let barn = match self.crop {
            Settlement::Grain => vec2(47., 27.),
            Settlement::Dairy => vec2(53., 29.),
            _ => vec2(43., 23.),
        };
        let shed = if self.variant.is_multiple_of(3) {
            vec2(27., 18.)
        } else {
            vec2(39., 20.)
        };
        let farm = |kind, x, z, size: Vec2, h, variant| Plot {
            centre: self.at(x, z),
            footprint: size * self.scale,
            height: h * self.scale,
            kind,
            variant,
        };
        [
            farm(b'c', -34., 22., vec2(23., 17.), 7., self.variant),
            farm(b'w', -25., -23., barn, 11., self.variant | 1),
            farm(b'w', 27., 23., shed, 8., self.variant | 2),
        ]
    }

    /// Two rows of storage bins. Grain farms have the largest capacity.
    pub fn bins(&self) -> (Vec2, usize, f32, f32) {
        let (n, r, h) = match self.crop {
            Settlement::Grain => (3, 6., 21. + (self.variant % 5) as f32),
            Settlement::Dairy => (2, 4.8, 15.),
            _ => (1, 4.5, 11.),
        };
        (self.at(28., -22.), n, r * self.scale, h * self.scale)
    }
}

// Test the entire footprint in map metres. A diagonal road can pass
// between samples in a large field without touching any of its corners.
fn crosses(lo: Vec2, hi: Vec2, a: Vec2, b: Vec2) -> bool {
    let centre = lo.midpoint(hi);
    let half = (hi - lo) * 0.5 + Vec2::splat(19.);
    let n = (b - a).perp();
    a.min(b).cmple(centre + half).all()
        && a.max(b).cmpge(centre - half).all()
        && n.dot(centre - a).abs() <= n.abs().dot(half)
}

impl Map {
    /// Reserve through roads, railways and waterworks for both farmyards
    /// and open-country paddocks. Bounds are in metres.
    pub fn field_crosses_route(&self, lo: Vec2, hi: Vec2) -> bool {
        let centre = lo.midpoint(hi);
        let half = (hi - lo) * 0.5;
        // On the scenery atlas the road and its shoulders occupy more
        // design metres. Keep the same verge around the wider ribbon.
        let extra = Vec2::splat((self.bridge_radius() - 19.).max(0.));
        let unit = self.size / crate::maps::PLAYABLE_SIZE as f32;
        // Reserve the loading apron too. Otherwise the co-op can plant
        // a windbreak through a neighbouring warehouse or market hall.
        let occupied = self.landmarks().iter().any(|site| {
            let delta = (centre - Vec2::from(site.centre) * unit).abs();
            delta
                .cmplt(half + (Vec2::from(site.size) * 0.5 + 20.) * unit)
                .all()
        });
        // Market includes the outdoor loading square between the buildings.
        let market =
            lo.x < 310. * unit && hi.x > -340. * unit && lo.y < 5060. * unit && hi.y > 4620. * unit;
        occupied
            || (self.index == Some(crate::maps::airfield::BOARD)
                && (market || crate::maps::airfield::intersects(lo.into(), hi.into(), self.size)))
            || self.water_lane_intersects(centre, half)
            || self.railway().intersects(centre, half, 22.)
            || self
                .roads
                .iter()
                .any(|&[a, b]| crosses(lo - extra, hi + extra, a.into(), b.into()))
            || self
                .secondary_roads
                .iter()
                .any(|&[a, b]| crosses(lo, hi, a.into(), b.into()))
    }
}

impl Districts<'_> {
    // The hamlet landmark is one house. Only residential plots add
    // households. The store, co-op office, barns and glasshouses do not.
    pub fn farm_homes(&self, id: usize, yards: &[Farmyard]) -> Vec<Vec2> {
        let site = &self.map.buildings[id];
        let mut houses = vec![Vec2::from(site.pos) / self.scale];
        for (n, block) in self.layout(id).blocks.iter().enumerate() {
            block.plots(self.scale, id * 41 + n, |_, _, plot| {
                if plot.kind == b'c' {
                    houses.push(plot.centre);
                }
            });
        }
        houses.extend(
            yards
                .iter()
                .map(|yard| yard.buildings()[0].centre / self.scale),
        );
        houses
    }

    pub fn road_crosses(&self, lo: Vec2, hi: Vec2, avenue: &[Vec2; 8], cross: [Vec2; 2]) -> bool {
        self.map.field_crosses_route(lo, hi)
            || avenue
                .array_windows::<2>()
                .any(|&[a, b]| crosses(lo, hi, a, b))
            || crosses(lo, hi, cross[0], cross[1])
    }

    pub fn farmland(&self, id: usize) -> Farmland {
        let b = &self.map.buildings[id];
        let crop = b.settlement;
        // Coordinates are metres relative to the cooperative. The
        // different strip widths and staggered ends follow local use.
        let strips: &[f32] = match crop {
            Settlement::Grain => &[
                -4610., -4200., -3770., -3190., -2750., -2240., -1740., -1250., -760., -428.,
                -120., 450., 738., 1120., 1580., 2210., 2730., 3060., 3480., 3970., 4400.,
            ],
            Settlement::Orchard => &[
                -2390., -2070., -1720., -1450., -1130., -895., -555., -372., -122., 200., 463.,
                825., 1050., 1450., 1740., 2020., 2310.,
            ],
            _ => &[
                -3700., -3310., -2980., -2480., -2040., -1550., -1110., -810., -434., -103., 382.,
                907., 1480., 1820., 2150., 2610., 3140., 3520.,
            ],
        };
        let rows = [
            -4520., -4020., -3680., -3230., -2670., -2270., -1880., -1560., -1100., -660., -385.,
            -103., 310., 570., 1020., 1520., 1800., 2240., 2550., 2990., 3400., 3990., 4510.,
        ];
        let centre = Vec2::from(b.pos);
        let layout = self.layout(id);
        let avenue = layout.avenue.map(|p| p * self.scale);
        let cross = layout.cross.map(|p| p * self.scale);
        let mut core_min = centre;
        let mut core_max = centre;
        for corner in layout.blocks.iter().flat_map(|block| block.edge) {
            core_min = core_min.min(corner * self.scale - 9.);
            core_max = core_max.max(corner * self.scale + 9.);
        }
        // In wooded valleys only the existing village clearing
        // supports crops. Keep pasture within its tree line.
        let clearing = Vec2::from(b.size) * 0.5 - Vec2::splat(65.);
        let wooded = self.map.cover(b.pos) > 0.35;
        let warp = |x: f32, z: f32| {
            let lean = [0.16, -0.23, 0.27, 0.08, -0.17][id % 5];
            let skew = (z.abs() - 400.).max(0.) * z.signum();
            let bend = (x.abs() - 390.).max(0.) * x.signum();
            let local = vec2(
                x + skew * lean,
                z + bend * 0.14 + (x / 315. + z / 540.).sin() * 54.,
            );
            centre
                + if wooded {
                    local * clearing / 1770.
                } else {
                    local
                }
        };
        let clear = |v: Vec2| {
            let point = v.to_array();
            v.abs().max_element() < self.map.size * 0.499
                && self.map.shore(point) > 100.
                && ((v - centre).abs().cmple(clearing).all() || self.map.cover(point) < 0.15)
                && self.map.buildings.iter().enumerate().all(|(n, other)| {
                    if n == id {
                        return true;
                    }
                    let other_pos = Vec2::from(other.pos);
                    let delta = (v - other_pos).abs() - Vec2::from(other.size) * 0.5;
                    delta.max_element() > 28.
                        && v.distance_squared(centre) < v.distance_squared(other_pos)
                })
        };
        let suitable = |bounds: [Vec2; 4]| {
            let middle = bounds.into_iter().sum::<Vec2>() * 0.25;
            let lo = bounds.into_iter().fold(bounds[0], Vec2::min);
            let hi = bounds.into_iter().fold(bounds[0], Vec2::max);
            if hi.cmpgt(core_min).all() && lo.cmplt(core_max).all() {
                return false;
            }
            if self.road_crosses(lo, hi, &avenue, cross)
                || self
                    .map
                    .parks
                    .iter()
                    .any(|park| park.intersects(lo.midpoint(hi), (hi - lo) * 0.5, self.scale))
            {
                return false;
            }
            clear(middle) && bounds.into_iter().all(clear)
        };
        let radius = if wooded {
            1750.
        } else {
            let reach = match crop {
                Settlement::Grain => 3610.,
                Settlement::Orchard => 1840.,
                _ => 2650.,
            };
            reach * (0.82 + ((id + self.id) % 5) as f32 * 0.08)
        };
        let mut parcels = Vec::new();
        for (j, &[north, south]) in rows.array_windows::<2>().enumerate() {
            for (i, &[west, east]) in strips.array_windows::<2>().enumerate() {
                let index = i * 7 + j * 13 + id;
                let offset = vec2((west + east) * 0.5, (north + south) * 0.5);
                if offset.length() > radius * (0.9 + (index % 5) as f32 * 0.05) {
                    continue;
                }
                let p = [
                    warp(west, north),
                    warp(west, south),
                    warp(east, south),
                    warp(east, north),
                ];
                let middle = p.into_iter().sum::<Vec2>() * 0.25;
                let bounds = p.map(|v| v.lerp(middle, 0.032));
                let fitted = fit_parcel(bounds, suitable).or_else(|| {
                    // Beside the village a street and the built core can cut
                    // a parcel in both directions. Keep a usable corner.
                    if !bounds
                        .iter()
                        .any(|p| p.cmpgt(core_min).all() && p.cmplt(core_max).all())
                    {
                        return None;
                    }
                    let mut corner = bounds;
                    for _ in 0..4 {
                        corner.rotate_left(1);
                        let [a, b, c, d] = corner;
                        let p = a.midpoint(b);
                        let q = c.midpoint(d);
                        if p.distance(a) >= 85.
                            && q.distance(d) >= 85.
                            && let Some(field) = fit_parcel([a, p, q, d], suitable)
                        {
                            return Some(field);
                        }
                    }
                    None
                });
                if let Some(bounds) = fitted {
                    parcels.push((index, bounds));
                }
            }
        }

        let count = match crop {
            Settlement::Grain => 9,
            Settlement::Dairy => 6,
            _ => 5,
        };
        let yards = reserve_yards(&mut parcels, centre, crop, count);
        let houses = self.farm_homes(id, &yards);
        let homes = houses.len();
        // Steep or wooded valleys have narrow clearings. Divide the
        // largest usable plots there rather than clearing more forest.
        let minimum = homes * (6 + (self.id + id) % 3);
        while parcels.len() < minimum {
            let area = |[a, b, c, d]: [Vec2; 4]| (a - c).perp_dot(b - d).abs();
            let Some((slot, _)) = parcels
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| area(a.1).total_cmp(&area(b.1)))
            else {
                break;
            };
            let (index, mut parent) = parcels[slot];
            if parent[0].distance(parent[1]) > parent[0].distance(parent[3]) {
                parent.rotate_left(1);
            }
            let [a, b, c, d] = parent;
            let split = [0.44, 0.55, 0.49][index % 3];
            let gap = 1.6 / a.distance(d);
            let left = [a, b, b.lerp(c, split - gap), a.lerp(d, split - gap)];
            let right = [a.lerp(d, split + gap), b.lerp(c, split + gap), c, d];
            // The stored cross product is twice the quadrilateral's area.
            // Leave narrow holdings intact above the five-field floor.
            if area(left).min(area(right)) < 3050. && parcels.len() >= homes * 5 {
                break;
            }
            parcels[slot] = (index, left);
            parcels.push((index + 5, right));
        }

        let mut plots = Vec::with_capacity(parcels.len());
        for (index, mut bounds) in parcels {
            if (index / 3).is_multiple_of(2) {
                bounds.rotate_left(1);
            }
            let width = bounds[0].distance(bounds[3]);
            let spacing = if crop == Settlement::Orchard {
                18.
            } else {
                38.
            };
            plots.push(Field {
                crop,
                index,
                shade: 1.,
                track: farm_track(bounds, [core_min, core_max], &avenue, cross)
                    .filter(|&[p, q]| {
                        !self
                            .map
                            .railway()
                            .intersects(p.midpoint(q), (q - p).abs() * 0.5, 15.)
                            && !self
                                .map
                                .water_lane_intersects(p.midpoint(q), (q - p).abs() * 0.5)
                    })
                    .map(|line| line.map(|p| p / self.scale)),
                bounds: bounds.map(|p| p / self.scale),
                width,
                rows: (width / spacing).round() as usize,
            });
        }

        Farmland {
            plots,
            yards,
            homes: houses,
        }
    }
}

// A through road or the edge of the village may cut off part of a field.
// Try the widest intact strips first. Leave narrow slivers fallow.
pub fn fit_parcel(mut p: [Vec2; 4], suitable: impl Fn([Vec2; 4]) -> bool) -> Option<[Vec2; 4]> {
    if suitable(p) {
        return Some(p);
    }
    for width in [0.82, 0.64, 0.46, 0.28] {
        for _ in 0..4 {
            p.rotate_left(1);
            let [a, b, c, d] = p;
            if a.distance(d) * width >= 85. && b.distance(c) * width >= 85. {
                let trimmed = [a, b, b.lerp(c, width), a.lerp(d, width)];
                if suitable(trimmed) {
                    return Some(trimmed);
                }
            }
        }
    }
    None
}

// Pick the end facing the village. The lane follows the original field edge.
// Only the headland is released from cultivation, leaving the crop beside it.
fn headland(
    mut bounds: [Vec2; 4],
    village: Vec2,
    variant: usize,
    crop: Settlement,
) -> Option<(Farmyard, [Vec2; 4])> {
    if bounds[0].distance(bounds[1]) > bounds[0].distance(bounds[3]) {
        bounds.rotate_left(1);
    }
    let [a, b, c, d] = bounds;
    if a.midpoint(b).distance_squared(village) > c.midpoint(d).distance_squared(village) {
        bounds.rotate_left(2);
    }
    let [a, b, c, d] = bounds;
    let depth = a.distance(d).min(b.distance(c));
    // Narrow woodland clearings can still fit a compact yard and its crop strip.
    for scale in [1., 0.84, 0.70, 0.62] {
        let split = 155. * scale / depth;
        if split > 0.73 {
            continue;
        }
        let p = a.lerp(d, split);
        let q = b.lerp(c, split);
        let gate = a.midpoint(b);
        let centre = gate.midpoint(p.midpoint(q));
        let half = vec2(60., 46.) * scale;
        let inside = [[a, b], [b, q], [q, p], [p, a]].iter().all(|&[l, r]| {
            let normal = (r - l).perp();
            normal.dot(centre - l) + normal.abs().dot(half) < 0.
        });
        if inside {
            let verge = if variant & 1 == 0 { a } else { b };
            return Some((
                Farmyard {
                    centre,
                    gate,
                    verge,
                    variant,
                    scale,
                    crop,
                },
                [p, q, c, d],
            ));
        }
    }
    None
}

fn reserve_yards(
    parcels: &mut [(usize, [Vec2; 4])],
    centre: Vec2,
    crop: Settlement,
    count: usize,
) -> Vec<Farmyard> {
    let mut choices: Vec<_> = parcels
        .iter()
        .enumerate()
        .filter_map(|(slot, &(seed, bounds))| {
            let (yard, field) = headland(bounds, centre, seed, crop)?;
            Some((slot, yard, field))
        })
        .collect();
    // Reserve compact headlands only if standard ones cannot support
    // three households. Extra yards would leave too little crop land.
    let full = choices
        .iter()
        .filter(|(_, yard, _)| yard.scale >= 0.70)
        .count();
    if full >= 3 {
        choices.retain(|(_, yard, _)| yard.scale >= 0.70);
    }
    let count = count.min(full.max(3));
    let mut yards: Vec<Farmyard> = Vec::new();
    let distance = |a: Vec2, b: Vec2| a.distance_squared(b);
    while !choices.is_empty() && yards.len() < count {
        // Spread yards over the whole holding, keeping larger silos in
        // open country and the compact pattern in narrow valley fields.
        let score = |yard: &Farmyard| {
            let closest = yards
                .iter()
                .map(|u| distance(yard.centre, u.centre))
                .fold(distance(yard.centre, centre), f32::min);
            closest * yard.scale.powi(2)
        };
        let slot = choices
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| score(&a.1).total_cmp(&score(&b.1)))
            .unwrap()
            .0;
        let (i, yard, field) = choices.swap_remove(slot);
        parcels[i].1 = field;
        yards.push(yard);
    }
    yards
}

#[test]
fn each_farming_village_has_at_least_three_working_farmyards() {
    for index in 0..crate::maps::COUNT {
        let map = crate::maps::scenery(index);
        for (id, site) in map.buildings.iter().enumerate() {
            if site.settlement.is_farm() {
                let farm = map.districts(index).farmland(id);
                for field in &farm.plots {
                    let [a, b, c, d] = field.bounds;
                    let area = (a - c).perp_dot(b - d).abs() * (map.size / 100.).powi(2) * 0.5;
                    assert!(area > 1500., "{} has a field of {area} m²", site.name);
                }
                assert!(
                    farm.yards.len() >= 3,
                    "{} only has {} farmyards",
                    site.name,
                    farm.yards.len()
                );
            }
        }
    }
}

#[test]
fn barley_cross_retains_its_western_crop_strip() {
    let map = crate::maps::scenery(0);
    let d = map.districts(0);
    let id = map
        .buildings
        .iter()
        .position(|s| s.name == "Barley Cross")
        .unwrap();
    let layout = d.layout(id);
    let mut low = Vec2::from(map.buildings[id].pos);
    let mut high = low;
    for p in layout.blocks.iter().flat_map(|b| b.edge) {
        low = low.min(p * d.scale - 9.);
        high = high.max(p * d.scale + 9.);
    }
    let edge = vec2(low.x, low.midpoint(high).y);
    let nearest = d
        .farmland(id)
        .plots
        .iter()
        .flat_map(|p| p.bounds)
        .map(|p| p * d.scale)
        .filter(|p| p.x <= edge.x)
        .map(|p| p.distance(edge))
        .fold(f32::INFINITY, f32::min);
    assert!(nearest < 195., "nearest field {nearest}");
}
// Connect a gate on the street-facing edge to the nearest village lane.
// Short tracks stay within the open verge of their own field.
fn farm_track(
    bounds: [Vec2; 4],
    [lo, hi]: [Vec2; 2],
    avenue: &[Vec2; 8],
    cross: [Vec2; 2],
) -> Option<[Vec2; 2]> {
    let mut closest = 110.;
    let mut track = None;
    for (i, &p) in bounds.iter().enumerate() {
        let q = bounds[(i + 1) % 4];
        let gate = p.lerp(q, 0.32);
        for &[a, b] in avenue.array_windows::<2>().chain(std::iter::once(&cross)) {
            let axis = b - a;
            let t = axis.dot(gate - a) / axis.length_squared();
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let end = a + axis * t;
            let distance = end.distance(gate);
            if distance < closest
                && (q - p).perp().dot(end - gate) > 0.
                && ((end.min(gate) - 8.).cmpge(hi).any() || (end.max(gate) + 8.).cmple(lo).any())
            {
                closest = distance;
                track = Some([gate, end]);
            }
        }
    }
    track
}

pub struct Field {
    pub crop: Settlement,
    pub shade: f32,
    pub track: Option<[Vec2; 2]>,
    pub index: usize,
    pub width: f32,
    pub rows: usize,
    pub bounds: [Vec2; 4],
}

impl Field {
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        let [a, b, c, d] = self.bounds;
        a.lerp(b, v).lerp(d.lerp(c, v), u)
    }
    pub fn strip(&self, left: f32, right: f32) -> [Vec2; 4] {
        [
            self.at(left, 0.),
            self.at(left, 1.),
            self.at(right, 1.),
            self.at(right, 0.),
        ]
    }
}

impl Field {
    /// Fruit trees follow the orientation and row spacing of each parcel.
    pub fn orchard(&self, scale: f32, mut visit: impl FnMut(Vec2, f32, usize)) {
        if self.crop != Settlement::Orchard {
            return;
        }
        let count = ((self.bounds[0] - self.bounds[1]).length() * scale / 15.) as usize;
        for i in 1..self.rows {
            for j in 1..count {
                let p = self.at(i as f32 / self.rows as f32, j as f32 / count as f32);
                let size = (i * 7 + j * 3 + self.index) % 4;
                visit(p, 2.9 + size as f32 * 0.37, size);
            }
        }
    }
    pub fn windbreaks(&self, scale: f32, mut visit: impl FnMut(Vec2, f32, usize)) {
        if let Some([a, b]) = self.track {
            let along = (b - a).normalize();
            let side = along.perp() * (2.9 / scale);
            for i in 1..((a.distance(b) * scale / 18.) as usize) {
                let q = a + along * (18. * i as f32 / scale) + side * 2.7;
                visit(q, 11., i % 2);
            }
        }
        let (a, b) = (self.bounds[0], self.bounds[1]);
        let count = ((b - a).length() * scale / 42.) as usize;
        for k in 1..count {
            let p = a.lerp(b, k as f32 / count as f32);
            visit(p, 9. + ((k + self.index) % 5) as f32, self.index % 2);
        }
    }
}

impl Farmyard {
    pub fn garden(&self, mut visit: impl FnMut(Vec2, f32)) {
        for x in [-51., -45., -39., -33., -27., -21., -15.] {
            visit(self.at(x, 37.), (8. + x.abs() % 5.) * self.scale);
        }
    }
}

impl Map {
    pub(in crate::maps) fn visit_farm_trees(&self, index: usize, mut emit: impl FnMut(Vec2, f32)) {
        let district = self.districts(index);
        let scale = district.scale;
        for (id, site) in self.buildings.iter().enumerate() {
            if !site.settlement.is_farm() {
                continue;
            }
            let farmland = district.farmland(id);
            for yard in farmland.yards {
                yard.garden(&mut emit);
            }
            for f in farmland.plots {
                f.orchard(scale, |p, r, _| emit(p * scale, 2. + 1.2 * r));
                f.windbreaks(scale, |p, h, _| emit(p * scale, h));
            }
        }
    }
}
