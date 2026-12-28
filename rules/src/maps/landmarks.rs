//! Objective architecture in playable metres. Roof IDs are shared with the
//! movement, sight, damage and garrison systems.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LandmarkKind {
    Nave,
    BellTower,
    FishHall,
    Keep,
    Bastion,
    Wall,
    SignalTower,
    Spire,
    MarketHall,
    Hangar,
    ControlTower,
    Terminal,
    Warehouse,
    Lighthouse,
    Headframe,
    Crusher,
}

#[test]
fn the_abbey_has_a_playable_nave() {
    let map = get(0);
    assert!((0..map.site_count()).any(|id| map.facility_name(id) == Some("Abbey nave")));
}

use LandmarkKind::*;

pub struct Landmark {
    pub kind: LandmarkKind,
    pub name: &'static str,
    pub centre: Point,
    pub size: Point,
    pub height: f32,
}

const fn site(
    kind: LandmarkKind,
    name: &'static str,
    x: i16,
    z: i16,
    w: u16,
    d: u16,
    h: u16,
) -> Landmark {
    Landmark {
        kind,
        name,
        centre: [x as f32, z as f32],
        size: [w as f32, d as f32],
        height: h as f32,
    }
}

// These are registered last, keeping the existing district and yard IDs stable.
impl Map {
    pub fn landmarks(&self) -> &'static [Landmark] {
        self.index.map_or(&[], |i| SITES[i])
    }
}

const SITES: [&[Landmark]; COUNT] = [ISLE, WARD, BASIN, SOUND, CROWN];

const ISLE: &[Landmark] = &[
    // The apse and stair stand on the surviving nave foundations. Short
    // wall returns leave infantry two exits from the cloister garden.
    site(Nave, "Abbey nave", -207, -220, 164, 66, 38),
    site(BellTower, "Abbey belfry", -315, -220, 36, 36, 71),
    site(Spire, "Eastern chapel", -98, -220, 40, 50, 54),
    site(Wall, "Cloister", -294, -124, 13, 98, 13),
    site(Wall, "Garth", -168, -136, 12, 69, 9),
    site(Wall, "South walk", -258, -58, 73, 13, 8),
    site(MarketHall, "Hospice", -392, -141, 56, 118, 23),
    site(BellTower, "Pilgrim gate", -377, -52, 23, 23, 34),
    site(Warehouse, "Tithe barn", 138, 139, 86, 34, 15),
    site(MarketHall, "Pilgrims’ inn", 58, 112, 40, 82, 18),
    // Both approaches to Jetty offer short bounds between covered lots.
    site(FishHall, "Fish auction", -120, 5133, 151, 42, 22),
    site(Warehouse, "Ice works", -247, 5096, 46, 103, 24),
    site(FishHall, "Net loft", -143, 5049, 94, 29, 16),
    site(Warehouse, "West chandlery", -358, 5258, 82, 46, 17),
    site(Warehouse, "Skiff store", -480, 5279, 54, 55, 15),
    site(Warehouse, "Salt store", -738, 5121, 92, 32, 19),
    site(FishHall, "East fish quay", 135, 5270, 130, 48, 21),
    site(Warehouse, "Sail loft", 250, 5297, 42, 109, 19),
    site(MarketHall, "Customs", 122, 5361, 78, 36, 17),
    site(Warehouse, "Boat builder", 380, 5128, 102, 46, 22),
    site(Warehouse, "Boiler shop", 486, 5097, 39, 76, 14),
    site(FishHall, "Curing shed", 733, 5280, 90, 38, 15),
    site(Lighthouse, "Jetty light", 64, 5109, 21, 21, 52),
    // Keep the north crossing's long armoured sightlines.
    site(SignalTower, "Weir gauge", -100, -5295, 17, 17, 34),
    site(Warehouse, "Sluice house", -162, -5287, 69, 36, 15),
];
const WARD: &[Landmark] = &[
    // Air station. Leave both the taxiway and the service road open.
    site(Hangar, "West cargo hangar", -1240, 1360, 186, 128, 42),
    site(Hangar, "Engine works", -970, 1360, 148, 98, 32),
    site(Hangar, "Overhaul bay", -700, 1360, 178, 120, 39),
    site(Hangar, "West flight", -430, 1360, 132, 92, 31),
    site(Hangar, "East flight", 430, 1360, 146, 92, 31),
    site(Hangar, "Air freight", 700, 1360, 180, 113, 41),
    site(Hangar, "Airframe shop", 970, 1360, 142, 108, 36),
    site(Hangar, "East cargo hangar", 1240, 1360, 190, 130, 43),
    site(ControlTower, "Air traffic control", -125, 1360, 44, 44, 76),
    site(Terminal, "Departures", 138, 1340, 168, 68, 27),
    site(Warehouse, "Flight operations", -205, 1320, 75, 52, 19),
    site(Warehouse, "Station fire crew", -176, 1438, 104, 36, 18),
    site(Warehouse, "Baggage handling", 128, 1434, 93, 44, 14),
    site(Hangar, "Hardened shelter", -985, 2240, 112, 84, 26),
    site(Hangar, "Hardened shelter", -1225, 2240, 112, 84, 26),
    site(Hangar, "Hardened shelter", 985, 2240, 112, 84, 26),
    site(Hangar, "Hardened shelter", 1225, 2240, 112, 84, 26),
    // The cathedral faces the compass rose from the north side of the plaza.
    site(Spire, "Cathedral spire", -98, -204, 62, 52, 99),
    site(Nave, "Cathedral choir", -98, -315, 76, 148, 46),
    site(BellTower, "Chapter tower", -168, -211, 34, 34, 65),
    site(BellTower, "Choir tower", -158, -371, 26, 26, 53),
    site(MarketHall, "Archives", -244, -354, 93, 46, 27),
    site(MarketHall, "Cathedral school", -324, -404, 40, 108, 24),
    site(Wall, "Choir walk", -216, -433, 156, 11, 12),
    site(MarketHall, "Exchange arcade", 120, -235, 54, 190, 26),
    site(MarketHall, "Court of guilds", 232, -181, 125, 46, 29),
    site(MarketHall, "Assay office", 201, -344, 56, 81, 27),
    site(MarketHall, "Civic arcade", 386, -435, 140, 43, 24),
    site(MarketHall, "Produce hall", -163, 4716, 142, 60, 23),
    site(FishHall, "Fresh market", 90, 4715, 110, 52, 21),
    site(MarketHall, "Cloth market", 201, 4695, 48, 119, 25),
    site(Warehouse, "Bonded stores", -224, 4920, 126, 53, 16),
    site(Warehouse, "Flour mill", -85, 4955, 60, 136, 25),
    site(Warehouse, "Old customs house", -318, 8170, 136, 81, 33),
    site(Warehouse, "Dock machine shop", 300, 8170, 153, 76, 28),
];
const BASIN: &[Landmark] = &[
    site(Headframe, "North shaft", 67, -6602, 47, 41, 64),
    site(Crusher, "Ore mill", 156, -6556, 87, 50, 39),
    site(Warehouse, "North sorting shed", 305, -6514, 127, 53, 22),
    site(Warehouse, "Cable shop", 302, -6606, 77, 37, 17),
    site(Crusher, "Rock breaker", -194, -6561, 71, 44, 31),
    site(Warehouse, "Haulier depot", -274, -6516, 47, 79, 18),
    site(Headframe, "South shaft", -242, 6662, 58, 42, 67),
    site(Crusher, "Limestone mill", -138, 6584, 99, 60, 38),
    site(Warehouse, "South sorting shed", -92, 6490, 133, 44, 19),
    site(Warehouse, "Pulveriser", -384, 6554, 101, 59, 22),
    site(Headframe, "Auxiliary shaft", -433, 6648, 37, 31, 43),
    site(Warehouse, "Rock shed", 84, 6512, 84, 44, 16),
    site(Headframe, "West winder", -3682, 3123, 41, 35, 44),
    site(Crusher, "West washery", -3582, 3150, 92, 56, 24),
    site(Headframe, "East winder", 3682, -3123, 41, 35, 49),
    site(Crusher, "East washery", 3582, -3150, 105, 53, 28),
];
const SOUND: &[Landmark] = &[
    site(Terminal, "Ferry concourse", -1995, -885, 150, 68, 33),
    site(Warehouse, "Ticket office", -2105, -709, 83, 41, 16),
    site(Warehouse, "West cold store", -1660, -908, 106, 51, 24),
    site(FishHall, "Fish depot", -1803, -698, 124, 45, 19),
    site(Lighthouse, "Ferry light", -1570, -870, 23, 23, 52),
    site(Lighthouse, "Beacon Rock", 1730, -889, 29, 29, 68),
    site(Terminal, "Beacon departures", 1950, -693, 179, 65, 32),
    site(Warehouse, "Freight office", 1975, -900, 94, 63, 21),
    site(Warehouse, "Ferry workshops", 1675, -683, 111, 57, 23),
    site(FishHall, "Smokehouse", 1621, -915, 99, 54, 19),
    // Rail spur and lumber exchange on the west, container freight on the east.
    site(Terminal, "Timber exchange", -2769, 3506, 157, 68, 32),
    site(Warehouse, "Log store", -2674, 3725, 191, 54, 23),
    site(Warehouse, "Saw shed", -2470, 3494, 152, 69, 26),
    site(Warehouse, "Kiln", -2472, 3769, 65, 129, 27),
    site(Warehouse, "Slipway shop", -2210, 3478, 107, 67, 18),
    site(FishHall, "Timber landing", -2090, 3725, 134, 46, 21),
    site(Lighthouse, "West breakwater", -1870, 3510, 26, 26, 51),
    site(Terminal, "Port authority", 2838, 3722, 158, 65, 36),
    site(Warehouse, "Customs shed", 2789, 3471, 198, 61, 25),
    site(Warehouse, "Imports", 2544, 3465, 142, 68, 27),
    site(Warehouse, "Exports", 2598, 3728, 159, 79, 23),
    site(Warehouse, "Container depot", 2300, 3488, 113, 60, 26),
    site(Warehouse, "Engineering", 2140, 3706, 112, 57, 23),
    site(Lighthouse, "East breakwater", 1850, 3674, 24, 24, 55),
];
const CROWN: &[Landmark] = &[
    // Gate at the foot of the royal walk, two return walls and an
    // upper keep. Gaps between the occupied walls are intentional.
    site(Keep, "Citadel keep", 1250, 734, 133, 89, 64),
    site(Bastion, "Palace gate", 1153, 869, 44, 44, 38),
    site(Bastion, "Palace gate", 1287, 882, 42, 42, 34),
    site(Wall, "West rampart", 1129, 744, 19, 165, 19),
    site(Wall, "East rampart", 1354, 764, 20, 157, 22),
    site(Bastion, "Royal battery", 1130, 615, 54, 53, 46),
    site(Bastion, "Garden tower", 1354, 626, 51, 51, 46),
    site(Wall, "High curtain", 1240, 607, 144, 20, 24),
    site(SignalTower, "Citadel standard", 1304, 484, 27, 27, 74),
    site(SignalTower, "Great beacon", -1310, -860, 49, 49, 88),
    site(Keep, "Beacon redoubt", -1226, -815, 112, 63, 49),
    site(Wall, "Signal stair", -1394, -810, 16, 106, 18),
    site(Bastion, "Signal gate", -1403, -717, 49, 45, 34),
    site(Bastion, "Watch house", -1117, -790, 47, 46, 32),
    site(Wall, "Lower curtain", -1216, -709, 119, 17, 21),
    site(Keep, "West fort", -3610, -233, 115, 79, 46),
    site(Bastion, "West guard", -3597, -150, 46, 46, 33),
    site(Bastion, "West guard", -3532, -152, 42, 42, 32),
    site(Wall, "West curtain", -3610, -302, 146, 18, 21),
    site(Keep, "East fort", 3622, 222, 107, 85, 52),
    site(Bastion, "East guard", 3599, 142, 45, 45, 34),
    site(Bastion, "East guard", 3498, 211, 44, 43, 34),
    site(Wall, "East curtain", 3610, 304, 143, 18, 20),
    site(SignalTower, "Calvary cross", -126, -4310, 26, 26, 42),
    site(BellTower, "Bell tower", 126, 4310, 37, 37, 56),
];

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, vec2};
    #[test]
    fn quarry_floors_sit_below_the_haul_benches() {
        let map = get(2);
        for [x, z] in [[88., -6660.], [-249., 6640.]] {
            let floor = map.height([x, z]);
            let rim = map.height([x, z + z.signum() * 180.]);
            assert!((map.height([x - 120., z]) - map.height([x + 120., z])).abs() < 16.);
            assert!(rim - floor > 25. && rim - floor < 90., "{floor} to {rim}");
        }
    }

    #[test]
    fn landmarks_leave_roads_rail_and_other_roofs_clear() {
        for i in 0..COUNT {
            let map = get(i);
            let first = map.site_count() - map.landmarks().len();
            for (id, l) in (first..).zip(map.landmarks()) {
                let c = Vec2::from(l.centre);
                let half = Vec2::from(l.size) * 0.5;
                let check = |valid: bool, problem: &str| {
                    assert!(valid, "{} {} {:?}: {problem}", map.name, l.name, l.centre);
                };
                check(map.structure_at(l.centre) == Some(id), "selection");
                check(map.nearby_ground(l.centre).is_some(), "entrance");
                check(!map.railway().intersects(c, half, 1.), "rail");
                for other in 0..id {
                    let (q, sz, _) = map.roof(other).unwrap();
                    check(
                        !(Vec2::from(q) - c)
                            .abs()
                            .cmplt(half + Vec2::from(sz) * 0.5 + 3.)
                            .all(),
                        "roof",
                    );
                }
                let mut lo = f32::MAX;
                let mut hi = f32::MIN;
                for x in [-1., 0., 1.] {
                    for z in [-1., 0., 1.] {
                        let p = (c + vec2(x, z) * half).to_array();
                        let y = map.height(p);
                        lo = lo.min(y);
                        hi = hi.max(y);
                        check(map.shore(p) > 3., "water");
                    }
                }
                check(hi - lo < 36., "grade");
                let mut trees = 0;
                map.visit_trees(c - half, c + half, true, |_, _, _| trees += 1);
                check(trees == 0, "trees");
                for (edges, width) in [
                    (&map.roads, HIGHWAY_WIDTH),
                    (&map.secondary_roads, LOCAL_WIDTH),
                ] {
                    for &[a, b] in edges {
                        let (a, b) = (Vec2::from(a), Vec2::from(b));
                        let pad = half + width / 2. + 1.;
                        let n = (b - a).perp();
                        let crosses = a.min(b).cmple(c + pad).all()
                            && a.max(b).cmpge(c - pad).all()
                            && n.dot(c - a).abs() <= n.abs().dot(pad);
                        check(!crosses, "road");
                    }
                }
            }
        }
    }
}

#[test]
fn farm_and_street_trees_stay_clear_of_landmark_walls() {
    for i in 0..COUNT {
        let map = get(i);
        let mut trees = vec![];
        map.visit_farm_trees(i, |p, _| trees.push(p));
        map.visit_street_trees(i, |p, _| trees.push(p));
        for l in map.landmarks() {
            let c = glam::Vec2::from(l.centre);
            let half = glam::Vec2::from(l.size) * 0.5;
            assert!(
                !trees.iter().any(|p| (*p - c).abs().cmplt(half + 1.).all()),
                "tree in {}",
                l.name
            );
        }
    }
}
