//! Sight checks share the same elevation, trees and structures as movement.
//! Small development plates without a street plan use the older landmark
//! index. A bit corresponds to one authored occupation site.
use super::*;

const N: usize = 20;

#[derive(Default, Debug)]
pub(super) struct Skyline {
    sectors: Vec<u128>,
    roofs: Vec<f32>,
}

fn sector(size: f32, p: Point) -> [usize; 2] {
    p.map(|x| (((x / size + 0.5) * N as f32) as usize).min(N - 1))
}

impl Skyline {
    pub(super) fn read(map: &Map) -> Self {
        assert!(map.buildings.len() <= u128::BITS as usize);
        let mut sectors = vec![0; N * N];
        let mut roofs = Vec::with_capacity(map.buildings.len());
        for (i, b) in map.buildings.iter().enumerate() {
            let [x, z] = b.pos;
            let [w, d] = b.size.map(|s| s * 0.5);
            let [left, top] = sector(map.size, [x - w, z - d]);
            let [right, bottom] = sector(map.size, [x + w, z + d]);
            for j in top..=bottom {
                for k in left..=right {
                    sectors[j * N + k] |= 1u128 << i;
                }
            }
            let base = [
                [x - w, z - d],
                [x - w, z + d],
                [x + w, z - d],
                [x + w, z + d],
            ]
            .into_iter()
            .map(|p| map.height(p))
            .fold(map.height(b.pos), f32::max);
            let h = match b.style {
                Style::Keep => 2.36,
                Style::Block if i.is_multiple_of(3) => 1.47,
                Style::Block => 2.14,
                Style::Hamlet | Style::Tank => 1.49,
                Style::Foundry => 1.79,
                Style::Shrine => 2.78,
            };
            roofs.push(base + (h + 0.09) * map.size / 100.);
        }
        Self { sectors, roofs }
    }

    fn candidates(&self, size: f32, from: Point, to: Point) -> u128 {
        let [a, b] = sector(size, from);
        let [c, d] = sector(size, to);
        let mut bits = 0;
        for j in b.min(d)..=b.max(d) {
            for i in a.min(c)..=a.max(c) {
                bits |= self.sectors[j * N + i];
            }
        }
        bits
    }
}

impl Building {
    /// Clip a sightline against the footprint. Garrisoned units look out of
    /// their own building, so either endpoint inside it exempts that roof.
    fn cuts_ray(&self, from: Point, to: Point, eye: f32, rise: f32, roof: f32) -> bool {
        let mut enter: f32 = 0.;
        let mut exit: f32 = 1.;
        for axis in 0..2 {
            let r = self.size[axis] * 0.5;
            let a = from[axis] - self.pos[axis];
            let d = to[axis] - from[axis];
            if d == 0. {
                if a.abs() > r {
                    return false;
                }
                continue;
            }
            let t = (-r - a) / d;
            let u = (r - a) / d;
            enter = enter.max(t.min(u));
            exit = exit.min(t.max(u));
        }
        enter > 0. && exit < 1. && enter <= exit && eye + (enter * rise).min(exit * rise) < roof
    }
}

impl Map {
    /// Use only public terrain, so the survey never indicates an occupant.
    pub fn sheltered_from_above(&self, point: Point, intact: impl Fn(usize) -> bool) -> bool {
        self.cover(point) > WOODLAND_THRESHOLD || self.structure_at(point).is_some_and(intact)
    }

    /// Check a ground lane within the observer's normal detection range.
    /// Low skimmers need both an exposed target and a clear ground lane.
    pub fn ground_visible_from(
        &self,
        lookout: Lookout,
        from: Point,
        to: Point,
        range: f32,
        intact: impl Fn(usize) -> bool,
    ) -> bool {
        match lookout {
            Lookout::Airborne => match self.air_sight(from, to, intact) {
                AirSight::Clear => true,
                AirSight::Partial => length(from, to) <= range * TREE_SIGHT_FACTOR,
                AirSight::Blocked => false,
            },
            Lookout::Skimmer
                if length(from, to) > OVERHEAD_COVER_RANGE
                    && self.sheltered_from_above(to, &intact) =>
            {
                false
            }
            _ => self.clear_sight_with(from, to, intact),
        }
    }

    pub fn clear_sight(&self, from: Point, to: Point) -> bool {
        self.clear_sight_with(from, to, |_| true)
    }

    pub fn clear_sight_with(&self, from: Point, to: Point, intact: impl Fn(usize) -> bool) -> bool {
        let steps = (length(from, to) * 2. * MID / self.size)
            .ceil()
            .clamp(2., 300.) as usize;
        // Squads fire from the side of a deep hollow. Keep half a metre
        // exposed above the old grade so the rim cannot blind both sides.
        let eye_level = |p| self.original_height(p) + 2. - self.crater_depth(p).min(1.5);
        let eye = eye_level(from);
        let rise = eye_level(to) - eye;
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            if self.height(interpolate(from, to, t)) > eye + rise * t {
                return false;
            }
        }
        if self.skyline.sectors.is_empty() {
            return !self.obstructed(from, to, eye, rise, intact);
        }
        let mut candidates = self.skyline.candidates(self.size, from, to);
        while candidates != 0 {
            let id = candidates.trailing_zeros() as usize;
            if intact(id)
                && self.buildings[id].cuts_ray(from, to, eye, rise, self.skyline.roofs[id])
            {
                return false;
            }
            candidates &= candidates - 1;
        }
        true
    }
}
