//! Stable IDs across authored and field-built cover. Even destroyed sites keep
//! their slot, so an old order can never switch to a newly constructed site.
use super::*;

fn integrity(volume: f32) -> f32 {
    (100. + 14. * volume.cbrt()).round()
}

pub(super) fn authored_integrity(size: Point, width: f32) -> f32 {
    let scale = 10_000. / width;
    integrity(size[0] * size[1] * scale * scale * 10.)
}

impl Defense {
    fn size(self) -> Point {
        if self.heavy { [6., 6.] } else { [8., 4.] }
    }
    pub fn max_hp(self) -> f32 {
        let [width, depth] = self.size();
        integrity(width * depth * 0.2)
    }
}

impl Site {
    /// Use the individual roof, even when several buildings share a town.
    pub fn tier_count(self) -> u8 {
        if self.defensive {
            1
        } else if self.size[0] * self.size[1] >= 250. {
            4
        } else {
            2
        }
    }

    fn tier_hp(self) -> f32 {
        self.max_hp / f32::from(self.tier_count())
    }

    pub fn tiers_left(self) -> u8 {
        (self.hp / self.tier_hp()).ceil() as u8
    }

    pub fn needs_breach(self) -> bool {
        self.hp > 0. && self.hp == self.small_arms_floor()
    }

    /// Reserve the last point in each tier for a breaching hit. A previous
    /// blast may already have left less than a point above the boundary.
    pub(super) fn small_arms_floor(self) -> f32 {
        if self.defensive {
            return 0.;
        }
        let boundary = f32::from(self.tiers_left().saturating_sub(1)) * self.tier_hp();
        (boundary + 1.).min(self.hp)
    }

    /// Authored roofs are axis aligned. Trace toward the centre in footprint
    /// space so a long wall intercepts more diagonal shots than a short one.
    pub(super) fn struck_face(self, source: Point) -> usize {
        let [x, z] = [source[0] - self.pos[0], source[1] - self.pos[1]];
        if x.abs() * self.size[1] > z.abs() * self.size[0] {
            if x > 0. { 1 } else { 3 }
        } else if z < 0. {
            2
        } else {
            0
        }
    }

    /// Distance to the closest point of the rotated footprint, zero inside.
    pub(super) fn distance_to(self, p: Point) -> f32 {
        let [x, z] = [p[0] - self.pos[0], p[1] - self.pos[1]];
        let (sin, cos) = self.heading.sin_cos();
        let across = (x * sin - z * cos).abs() - self.size[0] * 0.5;
        let along = (x * cos + z * sin).abs() - self.size[1] * 0.5;
        across.max(0.).hypot(along.max(0.))
    }

    pub fn contains(self, p: Point) -> bool {
        self.distance_to(p) == 0.
    }

    // Check the front wall first, then the sides and rear.
    pub(super) fn exit(self, map: &maps::Map) -> Option<Point> {
        // District sizes describe the selection area. Leave through the
        // landmark doorway, not the outer edge of a kilometre-wide town.
        if !self.defensive {
            return map.nearby_ground(self.pos);
        }
        let [w, d] = self.size;
        let (front, side, a, b) = (d / 2. + 0.75, w / 2. + 0.75, w / 4., d / 4.);
        let (sin, cos) = self.heading.sin_cos();
        [
            (0., front),
            (-a, front),
            (a, front),
            (-side, 0.),
            (side, 0.),
            (0., -front),
            (-side, b),
            (side, b),
            (-side, -b),
            (side, -b),
            (-a, -front),
            (a, -front),
        ]
        .into_iter()
        .map(|(x, z)| {
            [
                self.pos[0] + sin * x + cos * z,
                self.pos[1] - cos * x + sin * z,
            ]
        })
        .find(|&p| map.walkable(p))
    }
}

impl UnitType {
    pub(super) fn heavy_squad(&self) -> bool {
        self.category == "INF"
            && self
                .weapons
                .iter()
                .any(|w| w.tags.iter().any(|tag| tag == "heavy"))
    }
    /// Duration of entering or leaving cover, also used for the visible file of troops.
    pub fn entry_ticks(&self) -> u32 {
        if self.heavy_squad() { 5 * HZ } else { 2 * HZ }
    }
}

impl State {
    pub fn building(&self, id: usize) -> Option<Site> {
        let hp = *self.buildings.get(id)?;
        let map = self.map();
        if let Some((pos, size, _)) = map.roof(id) {
            return Some(Site {
                pos,
                size,
                heading: PI / 2.,
                capacity: 2,
                defensive: false,
                heavy: false,
                hp,
                max_hp: authored_integrity(size, map.size),
            });
        }
        let d = *self.defenses.get(id - map.site_count())?;
        Some(Site {
            pos: d.pos,
            size: d.size(),
            heading: d.heading,
            capacity: if d.heavy { 1 } else { 2 },
            defensive: true,
            heavy: d.heavy,
            hp,
            max_hp: d.max_hp(),
        })
    }

    pub fn building_at(&self, p: Point) -> Option<usize> {
        let fixed = self.map().site_count();
        (fixed..self.buildings.len())
            .rev()
            .chain(self.map().structure_at(p))
            .find(|&id| {
                self.building(id)
                    .is_some_and(|site| site.hp > 0. && site.contains(p))
            })
    }

    pub(super) fn dig_in(&mut self, i: usize) {
        let u = &mut self.units[i];
        let defense = Defense {
            pos: u.pos,
            heading: u.defense_heading.take().unwrap_or(u.heading),
            heavy: u.data().heavy_squad(),
        };
        u.building = Some(self.buildings.len());
        u.dug_in = true;
        self.defenses.push(defense);
        self.buildings.push(defense.max_hp());
    }
}
