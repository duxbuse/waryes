//! Open-country trees form short groups at the ends of paths and on
//! field boundaries. Sparse silhouettes in the base mesh survive zooming.
use super::*;
use water::METRES;
use woods::byte;

impl Board {
    // Deployed columns spread out beyond the pavement on the open haul
    // routes. Keep the whole crown or pole arm outside their running room.
    // Coordinates and radius are in scene units, lane queries in atlas metres.
    pub(in crate::terrain) fn clear_roadside(&self, p: Vec2, radius: f32) -> bool {
        let centre = p * self.scale;
        let clearance = if matches!(self.id, maps::airfield::BOARD | 2) {
            21. / METRES
        } else {
            0.
        };
        let free = |local, edge: f32| {
            let extra = (clearance - edge).max(0.);
            !near_lane(self.map, centre, local, (radius + extra) * self.scale)
        };
        free(true, LOCAL_PAVEMENT * 0.5 / self.scale)
            && free(false, PAVEMENT * 0.5 / METRES)
            && (self.id != 2 || !self.on_haul_track(p * METRES, radius * METRES))
    }

    // A low, irregular mound of foliage with a sunward crown. These small
    // isolated bushes do not imply the full forest concealment of groves.
    pub(in crate::terrain) fn thicket(&self, mesh: &mut Batch, p: Vec2, r: f32, seed: u32) {
        // The broad verge samples cannot exclude an oblique crossing in
        // between, especially on the outside of a bend. Check each crown.
        if !self.clear_roadside(p, 1.25 * r) {
            return;
        }
        let top = [0x84944c, 0x7c8648, 0x98703e, 0xc3d2d3, 0x9b923e][self.id];
        let dark = [0x32452a, 0x3e4f35, 0x514334, 0x33434a, 0x3c492d][self.id];
        // The orchard crown has three spreading boughs and a sunlit cap.
        // Keep it low enough that the foliage reaches down to the bank.
        let leaf = mix(dark, top, 0.36 + 0.56 * byte(seed, 1));
        let height = r * (0.93 + 0.48 * byte(seed, 0));
        self.plant_tree(mesh, p, height, r * 1.08, leaf, Species::Apple);
    }

    pub(in crate::terrain) fn field_path(
        &self,
        mesh: &mut Batch,
        a: Vec2,
        b: Vec2,
        width: f32,
        colour: u32,
    ) {
        let n = (b - a).normalize_or_zero().perp() * width * 0.5;
        self.drape(
            mesh,
            [a - n, a + n, b + n, b - n].map(|p| p / METRES),
            0.174,
            colour,
        );
    }
}

#[test]
fn hedges_have_several_leaf_clusters_inside_the_road_clearance() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let radius = 4. / METRES;
        let p = (-30..-10)
            .map(|x| vec2(x as f32, -21.))
            .find(|&p| b.clear_roadside(p, 1.25 * radius))
            .unwrap();
        let mut land = Batch::default();
        b.thicket(&mut land, p, radius, 381);
        let mut tips = Vec::new();
        for (&[x, _, z], color) in land.points.iter().zip(&land.colors) {
            let q = vec2(x, z);
            assert!(q.distance(p) <= 1.25 * radius);
            if color[3] >= 3. && !tips.contains(&q) {
                tips.push(q);
            }
        }
        assert!(tips.len() >= 3, "map {id} has {} leafy tips", tips.len());
    }
}

#[test]
fn verge_shrubs_cannot_spill_into_an_intersecting_lane() {
    let b = Board::new(0);
    let [a, bend] = b.map.roads[0].map(Vec2::from);
    let p = (a + bend) * 0.5 / b.scale;
    let mut land = Batch::default();
    b.thicket(&mut land, p, 4. / METRES, 2);
    assert!(land.points.is_empty());
}

#[test]
fn the_pumps_column_has_room_beside_the_supply_lane() {
    let mut board = Board::new(2);
    board.close_detail = true;
    let column = vec2(-5790., 3483.);
    let mut geo = Geometry::default();
    board.roadside_details(&mut geo, (column / (METRES * 2.)).floor().as_ivec2());
    let mut poles = 0;
    for &[x, y, z] in &geo.land.points {
        let p = vec2(x, z);
        let height = (y - board.surface(p)) * METRES;
        if (p * METRES - column).length() > 93. || height < 2. {
            continue;
        }
        assert!(
            !near_lane(board.map, p * board.scale, true, 17. * board.scale / METRES),
            "obstruction at {} ({height}m)",
            p * METRES
        );
        if height > 11. {
            poles += 1;
        }
    }
    assert!(poles > 0, "keep the line of poles outside the road");
}
