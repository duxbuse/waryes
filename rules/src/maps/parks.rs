//! Protected land uses the atlas scale. Boundaries follow ridges, headlands
//! and clearings. Forest cover fades over the last kilometre of each reserve.
use super::{Map, Point, offset, smooth};
use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Designation {
    National,
    Forest,
    Nature,
}

#[derive(Debug)]
pub struct Park {
    pub name: &'static str,
    designation: Designation,
    // The ranger station is the local origin. Each pair is an offset
    // from the station in hundredths of the board width, in boundary order.
    station: [i8; 2],
    boundary: &'static [(i8, i8)],
}

impl Park {
    pub fn centre(&self, scale: f32) -> Point {
        self.station.map(|c| c as f32 * scale)
    }
    /// Signed polygon area, converted from atlas units to square kilometres.
    pub fn area_km2(&self, scale: f32) -> f32 {
        let twice = self
            .edges()
            .map(|[[x, z], [u, v]]| x * v - z * u)
            .sum::<f32>();
        twice.abs() * 0.5 * (scale / 1000.).powi(2)
    }

    pub fn label(&self) -> &'static str {
        match self.designation {
            Designation::National => "National park",
            Designation::Forest => "Forest reserve",
            Designation::Nature => "Nature reserve",
        }
    }
    pub fn is_national(&self) -> bool {
        self.designation == Designation::National
    }
    pub fn is_forest(&self) -> bool {
        self.designation == Designation::Forest
    }
    fn edges(&self) -> impl Iterator<Item = [Point; 2]> {
        self.boundary
            .iter()
            .zip(self.boundary.iter().cycle().skip(1))
            .map(|(&a, &b)| [a, b].map(|(x, z)| [x as f32, z as f32]))
    }
    fn local(&self, p: Point, scale: f32) -> Point {
        let [x, z] = self.station;
        [p[0] / scale - x as f32, p[1] / scale - z as f32]
    }
    pub fn contains(&self, p: Point, scale: f32) -> bool {
        let [x, z] = self.local(p, scale);
        if x.abs().max(z.abs()) > 10. {
            return false;
        }
        let mut inside = false;
        for [[a, b], [c, d]] in self.edges() {
            if (z < b) != (z < d) && x < a + (z - b) * (c - a) / (d - b) {
                inside = !inside;
            }
        }
        inside
    }

    // A reserve can jut into a parcel between its corners. Test the
    // entire boundary against the parcel envelope in local atlas units.
    pub(super) fn intersects(&self, centre: Vec2, half: Vec2, scale: f32) -> bool {
        let p = Vec2::from(self.local(centre.into(), scale));
        let half = half / scale;
        if (p.abs() - half).max_element() > 10. {
            return false;
        }
        self.contains(centre.into(), scale)
            || self.edges().any(|edge| {
                let [a, b] = edge.map(Vec2::from);
                let normal = (b - a).perp();
                a.min(b).cmple(p + half).all()
                    && a.max(b).cmpge(p - half).all()
                    && normal.dot(p - a).abs() <= normal.abs().dot(half)
            })
    }
}

impl Map {
    pub fn park_at(&self, p: Point) -> Option<&'static Park> {
        self.parks
            .iter()
            .find(|park| park.contains(p, self.size / 100.))
    }
}

pub(super) fn cover(parks: &[Park], p: Point, scale: f32) -> f32 {
    let Some(park) = parks.iter().find(|park| park.contains(p, scale)) else {
        return 0.;
    };
    let local = park.local(p, scale);
    let edge = park.edges().map(|e| offset(local, e)).fold(1., f32::min);
    let [x, z] = local;
    // Open fern meadows in the nature reserves, denser old growth in
    // the forestry reserves. Keep a stand around the central trailhead.
    let canopy = if park.is_forest() {
        1.
    } else {
        let exposure = (x * 1.1 + z * 0.74).sin() * (z * 1.5 - x * 0.38).sin();
        let thinning = if park.is_national() { 0.46 } else { 0.89 };
        1. - thinning * smooth(exposure)
    };
    smooth(edge) * canopy
}

const fn site(
    name: &'static str,
    designation: Designation,
    station: [i8; 2],
    boundary: &'static [(i8, i8)],
) -> Park {
    Park {
        name,
        designation,
        station,
        boundary,
    }
}

use Designation::*;
#[rustfmt::skip]
const PROTECTED: [[Park;3];super::COUNT] = [
    [
        site("Raven Crags",National,[-24,-38],&[(-8,1),(-5,-3),(-6,-5),(-2,-7),(4,-7),(5,-4),(3,-2),(7,1),(5,5),(2,7),(-3,6),(-2,3),(-6,4)]),
        site("Pine Barrens",Forest,[42,8],&[(-4,-2),(0,-4),(4,-3),(3,0),(5,2),(2,4),(-2,4),(-4,1)]),
        site("Blackwater Moor",Nature,[-22,40],&[(-6,2),(-4,-3),(-1,-6),(3,-5),(2,-2),(6,1),(4,3),(4,6),(-1,5),(-2,3)]),
    ],
    [
        site("Ashen Heights",National,[-42,-42],&[(-5,2),(-4,-2),(-5,-4),(-1,-5),(3,-4),(6,-1),(3,1),(5,3),(2,5),(-2,4),(-3,2)]),
        site("The Coppice",Forest,[44,18],&[(-3,-2),(0,-4),(3,-2),(2,0),(4,1),(1,3),(-3,2)]),
        site("Ember Marsh",Nature,[2,-44],&[(-4,1),(-3,-1),(0,-3),(1,-2),(3,-2),(3,0),(2,3),(-1,3),(-1,1)]),
    ],
    [
        site("Sawtooth Range",National,[40,-38],&[(-7,-3),(-3,-4),(-2,-7),(2,-6),(4,-3),(7,-4),(7,2),(4,5),(0,7),(0,3),(-4,4),(-6,2)]),
        site("Copperwood",Forest,[-42,2],&[(-3,-4),(1,-4),(4,-2),(3,0),(4,3),(0,4),(-2,1),(-5,0)]),
        site("Ochre Downs",Nature,[-18,42],&[(-5,1),(-4,-2),(-2,-5),(1,-3),(5,-3),(4,1),(1,4),(-3,5)]),
    ],
    [
        site("Whitehorn",National,[-40,-40],&[(-7,3),(-6,-1),(-7,-3),(-3,-7),(0,-6),(2,-7),(6,-3),(4,0),(7,3),(2,5),(-1,4),(-3,6)]),
        site("Snowpine",Forest,[12,-22],&[(-6,0),(-3,-4),(1,-4),(4,-2),(5,2),(2,5),(-1,3),(-2,5),(-4,3)]),
        site("West Head",Nature,[-42,32],&[(-4,-4),(-1,-5),(2,-3),(5,0),(3,4),(-1,5),(-5,3),(-3,1)]),
    ],
    [
        site("Crownfall",National,[-34,38],&[(-8,1),(-6,-5),(-3,-8),(1,-6),(5,-7),(8,-3),(5,0),(8,3),(4,7),(-1,6),(-3,8),(-5,5),(-4,2)]),
        site("Kingswood",Forest,[18,16],&[(-5,1),(-3,-3),(0,-5),(4,-3),(3,-1),(5,1),(2,5),(-1,5),(-2,2)]),
        site("Stag Fell",Nature,[-36,-42],&[(-5,-2),(-2,-3),(2,-5),(5,-3),(4,1),(1,5),(-2,4),(-5,1)]),
    ],
];

pub(super) fn parks(index: usize) -> &'static [Park] {
    &PROTECTED[index]
}

#[test]
fn a_reserve_tip_can_enter_a_field_between_its_corners() {
    let park = site("Spur", Nature, [0, 0], &[(-2, 0), (0, 2), (2, 0)]);
    let centre = Vec2::new(0., 210.);
    let half = Vec2::new(50., 20.);
    for sign in [
        Vec2::ONE,
        Vec2::NEG_ONE,
        Vec2::new(1., -1.),
        Vec2::new(-1., 1.),
    ] {
        assert!(!park.contains((centre + sign * half).into(), 100.));
    }
    assert!(!park.contains(centre.into(), 100.));
    assert!(park.intersects(centre, half, 100.));
    assert!(!park.intersects(centre + Vec2::Y * 20., half, 100.));
}

#[test]
fn parks_have_forests_and_keep_towns_and_roads_clear() {
    for i in 0..super::COUNT {
        let map = super::get(i);
        let scale = map.size / 100.;
        assert_eq!(map.parks.len(), 3, "{} has missing reserves", map.name);
        for (site, kind) in map.parks.iter().zip([National, Forest, Nature]) {
            assert_eq!(site.designation, kind);
            let p = site.centre(scale);
            assert_eq!(map.park_at(p).unwrap().name, site.name);
            assert!(map.cover(p) > 0.75);
            let mut count = 0;
            let mut wooded = 0;
            for i in -40..=40 {
                for j in -40..=40 {
                    let q = [
                        p[0] + scale * 0.25 * i as f32,
                        p[1] + scale * 0.25 * j as f32,
                    ];
                    if site.contains(q, scale) {
                        count += 1;
                        wooded += u32::from(map.cover(q) > 0.45);
                        assert!(
                            map.ground(q) && map.shore(q) > 0. && !map.paved(q),
                            "{} crosses water or a road at {q:?}",
                            site.name
                        );
                        assert!(
                            map.buildings
                                .iter()
                                .all(|b| super::length(q, b.pos) > 2. * scale)
                        );
                    }
                }
            }
            assert!(
                count > 250 && wooded * 2 > count,
                "{} lacks forest cover",
                site.name
            );
            let survey_area = count as f32 * (scale / 4000.).powi(2);
            assert!((site.area_km2(scale) - survey_area).abs() < survey_area * 0.04);
            println!(
                "{} / {} / {:.2} km², {}% woodland",
                map.name,
                site.name,
                site.area_km2(scale),
                100 * wooded / count
            );
        }
    }
}
