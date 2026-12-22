//! Potable-water distribution. The first metres of each line share the
//! pump house outlet. Each branch terminates in a town's street main.
use super::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    sync::OnceLock,
};

pub(crate) struct WaterMain {
    pub town: usize,
    pub path: Vec<Vec2>,
}

pub(crate) fn water_mains(id: usize) -> &'static [WaterMain] {
    static MAINS: [OnceLock<Vec<WaterMain>>; maps::COUNT] =
        [const { OnceLock::new() }; maps::COUNT];
    MAINS[id].get_or_init(|| {
        let board = Board::new(id);
        (0..board.map.buildings.len())
            .map(|town| board.main_to(town))
            .collect()
    })
}

// A reservoir often lies between its own pumping station and a town.
// Search for a dry route around that shore, then straighten each long
// section. The ground-unit graph would route pipes along road decks.
impl Board {
    fn main_to(&self, town: usize) -> WaterMain {
        let lake = self.map.supply(town);
        let dam = Vec2::from(lake.dam(self.scale));
        let dir = (dam.y - lake.centre(self.scale)[1]).signum();
        let start = dam + vec2(28., 206. * dir);
        let end = self.map.buildings[town]
            .portals()
            .map(Vec2::from)
            .into_iter()
            .min_by(|a, b| {
                a.distance_squared(start)
                    .total_cmp(&b.distance_squared(start))
            })
            .unwrap();
        let mut path = vec![start];
        // Cinder Ward's eastern canal splits the island from Greengage
        // and Winnow. Use the two service strips of the -12 causeway.
        if self.id == 1 && matches!(town, 29 | 31) {
            let z = -12. * self.scale + if town == 29 { 65. } else { -65. };
            self.extend_main(&mut path, vec2(8.5 * self.scale, z));
            path.push(vec2(13.5 * self.scale, z));
        }
        self.extend_main(&mut path, end);
        WaterMain { town, path }
    }

    fn extend_main(&self, path: &mut Vec<Vec2>, end: Vec2) {
        let start = *path.last().unwrap();
        if !self.pipe_clear(start, end) {
            let mut branch = self.pipe_detour(start, end);
            let mut p = start;
            while let Some(i) = branch.iter().position(|&q| self.pipe_clear(p, q)) {
                p = branch[i];
                path.push(p);
                if self.pipe_clear(p, end) {
                    break;
                }
                branch.truncate(i);
            }
        }
        path.push(end);
    }

    fn pipe_clear(&self, a: Vec2, b: Vec2) -> bool {
        let steps = (a.distance(b) / 65.).ceil().max(1.) as usize;
        (1..=steps).all(|i| {
            let p = a.lerp(b, i as f32 / steps as f32).to_array();
            self.map.shore(p) > 55. && self.map.park_at(p).is_none()
        })
    }

    fn pipe_detour(&self, start: Vec2, end: Vec2) -> Vec<Vec2> {
        const STEP: f32 = 320.;
        let pos = |k: [i32; 2]| start + Vec2::from_array(k.map(|i: i32| i as f32)) * STEP;
        let mut best = HashMap::from([([0, 0], (0, [0, 0]))]);
        let mut queue = BinaryHeap::from([Reverse((0, 0, [0, 0]))]);
        while let Some(Reverse((_, dist, mut key))) = queue.pop() {
            if best[&key].0 != dist {
                continue;
            }
            let p = pos(key);
            if p.distance(end) < STEP * 1.5 && self.pipe_clear(p, end) {
                let mut points = vec![];
                while key != [0, 0] {
                    points.push(pos(key));
                    key = best[&key].1;
                }
                return points;
            }
            for x in -1..=1 {
                for z in -1..=1 {
                    let n = [key[0] + x, key[1] + z];
                    let next = dist + if x * z == 0 { 320 } else { 453 };
                    if best.get(&n).is_some_and(|&(cost, _)| cost <= next) {
                        continue;
                    }
                    let q = pos(n);
                    if q.abs().max_element() > self.map.size * 0.49 || !self.pipe_clear(p, q) {
                        continue;
                    }
                    queue.push(Reverse((next + q.distance(end) as i32, next, n)));
                    best.insert(n, (next, key));
                }
            }
        }
        // An isolated island would need a buried siphon.
        vec![]
    }
}

#[test]
fn water_mains_reach_every_assigned_town_and_avoid_reserves() {
    let mut problems = vec![];
    for index in 0..maps::COUNT {
        let b = Board::new(index);
        let mains = water_mains(index);
        assert_eq!(mains.len(), b.map.buildings.len());
        let mut km = 0.;
        for (i, m) in mains.iter().enumerate() {
            assert_eq!(m.town, i);
            let town = &b.map.buildings[i];
            let lake = b.map.supply(i);
            let origin = Vec2::from(lake.dam(b.scale));
            let dir = (origin.y - lake.centre(b.scale)[1]).signum();
            assert_eq!(m.path[0], origin + vec2(28., 206. * dir));
            assert!(town.portals().contains(&m.path.last().unwrap().to_array()));
            for &[p, q] in m.path.array_windows::<2>() {
                let n = (p.distance(q) / 10.).ceil() as usize;
                assert!(n > 0);
                km += p.distance(q) / 1000.;
                for j in 0..=n {
                    let v = p.lerp(q, j as f32 / n as f32);
                    if (b.map.shore(v.into()) <= 8. && !b.map.road(v.into()))
                        || b.map.park_at(v.into()).is_some()
                    {
                        problems.push(format!("{} to {} near {v}", lake.name, town.name));
                        break;
                    }
                }
            }
        }
        println!(
            "{} | {} service mains | {km:.1} km",
            b.map.name,
            mains.len()
        );
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// The exposed headers sit on the pump court. Country mains are recessed
// to grade. Pavement, level crossings and buildings cover the ducts.
const BLUE: u32 = 0x4e9eb0;
const RIM: u32 = 0xb1d0c8;

fn pipe(land: &mut Batch, a: Vec3, b: Vec3, radius: f32, colour: u32) {
    let axis = (b - a).normalize();
    let side = axis.cross(Vec3::Y).normalize();
    let up = side.cross(axis);
    let mut prev = side * radius;
    for i in 1..=8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let next = (side * c + up * s) * radius;
        land.quad(a + prev, b + prev, b + next, a + next, colour);
        prev = next;
    }
}

impl Board {
    pub(super) fn discharge(&self, land: &mut Batch, lake: &maps::Reservoir, height: f32) {
        let u = self.scale.recip();
        let dam = Vec2::from(lake.dam(self.scale));
        let dir = (dam.y - lake.centre(self.scale)[1]).signum();
        let pad = |x, z, h| point((dam + vec2(x, dir * z)) * u, (height + h) * u);
        let junction = (dam + vec2(28., 206. * dir)) * u;
        let base = point(junction, self.surface(junction));
        for x in [28., 39.] {
            let at = |z| pad(x, z, 5.3);
            pipe(land, at(121.), at(154.), 2.6 * u, BLUE);
            for z in [126., 142., 151.] {
                pipe(land, at(z - 0.65), at(z + 0.65), 3. * u, BRASS);
            }
            land.taper(at(134.), 2.8 * u, 1.8 * u, 5. * u, 8, METAL);
            land.taper(
                at(134.) + Vec3::Y * 5. * u,
                3. * u,
                3. * u,
                0.9 * u,
                10,
                BRASS,
            );
            let end = base + vec3(x - 28., 1.8, 0.) * u;
            pipe(land, at(154.), end, 2.6 * u, BLUE);
            let mid = at(154.).midpoint(end);
            let tangent = (end - at(154.)).normalize() * u;
            pipe(land, mid - tangent, mid + tangent, 3. * u, RIM);
        }
        if self.draw_ruin(land, junction + vec2(5.5, 0.) * u) {
            return;
        }
        land.block(base + vec3(5.5, 1., 0.) * u, vec3(23., 7., 11.) * u, METAL);
        land.block(base + vec3(5.5, 4.8, 0.) * u, vec3(24., 1., 12.) * u, BLUE);
        for x in [0., 11.] {
            land.taper(
                base + vec3(x, 5., 0.) * u,
                3. * u,
                2.5 * u,
                1.8 * u,
                10,
                BRASS,
            );
        }
    }

    // Cover every run even between detail tiles and the chart threshold.
    fn pipe_stripe(&self, land: &mut Batch, [a, b]: [Vec2; 2], width: f32, y: f32, paint: u32) {
        let t = (b - a).normalize() * (width * 0.5);
        let n = t.perp();
        self.drape(
            land,
            [a - t - n, a - t + n, b + t + n, b + t - n].map(|p| p / self.scale),
            y,
            paint,
        );
    }

    pub(super) fn main_beds(&self, land: &mut Batch) {
        let u = self.scale.recip();
        for main in water_mains(self.id) {
            for &span in main.path.array_windows::<2>() {
                self.pipe_stripe(land, span, 6.4, 0.215, 0x343a40);
                self.pipe_stripe(land, span, 3.8, 0.265, BLUE);
            }
            // Each street connection ends in a flush, brass-edged meter cover.
            let p = *main.path.last().unwrap() * u;
            let cap = point(p, self.surface(p));
            land.taper(
                cap - Vec3::Y * 1.4 * u,
                4.4 * u,
                4.4 * u,
                2.05 * u,
                12,
                METAL,
            );
            land.taper(
                cap + Vec3::Y * 0.65 * u,
                3.5 * u,
                3.5 * u,
                0.08 * u,
                12,
                BRASS,
            );
            land.taper(
                cap + Vec3::Y * 0.73 * u,
                2.9 * u,
                2.9 * u,
                0.08 * u,
                12,
                BLUE,
            );
        }
    }

    pub(in crate::terrain) fn main_chart(&self, land: &mut Batch, pixel: f32) {
        // At battlefield scale leave the road and railway chart uncluttered.
        if pixel > 45. {
            return;
        }
        for main in water_mains(self.id) {
            for &span in main.path.array_windows::<2>() {
                self.pipe_stripe(land, span, pixel * 1.85, 0.78, 0x253c49);
                self.pipe_stripe(land, span, pixel * 1.11, 0.95, 0x73c7cf);
            }
        }
    }

    pub(in crate::terrain) fn main_detail(&self, land: &mut Batch, tile: IVec2) {
        let width = self.scale * 2.;
        let low = tile.as_vec2() * width;
        let high = low + Vec2::splat(width);
        let u = self.scale.recip();
        let foot = |p: Vec2| point(p * u, self.surface(p * u) - 0.71 * u);
        for main in water_mains(self.id) {
            for &[a, b] in main.path.array_windows::<2>() {
                if a.max(b).cmplt(low).any() || a.min(b).cmpge(high).any() {
                    continue;
                }
                let n = (a.distance(b) / 23.).ceil() as usize;
                for i in 0..n {
                    let [l, r] = [i, i + 1].map(|k| a.lerp(b, k as f32 / n as f32));
                    let m = l.midpoint(r);
                    if m.cmplt(low).any() || m.cmpge(high).any() {
                        continue;
                    }
                    let half = (l - r).abs() * 0.5 + Vec2::splat(2.);
                    if near_lane(self.map, m, false, 15.)
                        || near_lane(self.map, m, true, 15.)
                        || self.map.railway().intersects(m, half, 0.)
                        || self.map.water_lane_intersects(m, half)
                        || !self.map.walkable(m.into())
                    {
                        continue;
                    }
                    let (p, q) = (foot(l), foot(r));
                    pipe(land, p, q, 1.85 * u, BLUE);
                    let tangent = (q - p).normalize() * 0.55 * u;
                    pipe(
                        land,
                        p - tangent,
                        p + tangent,
                        2.12 * u,
                        if i % 4 == 0 { BRASS } else { RIM },
                    );
                }
            }
        }
    }
}
