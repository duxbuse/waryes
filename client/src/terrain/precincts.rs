//! The ground under an objective survives a building's destruction.
use super::*;
use maps::LandmarkKind::*;
use water::METRES;
use woods::{byte, pattern};

#[test]
fn ruins_retire_the_radar_lenses_and_winding_gear() {
    for (id, moving) in [(0, 1), (1, 1), (2, 5), (3, 4)] {
        let mut board = Board::new(id);
        let mut live = Geometry::default();
        board.landmarks(&mut live);
        assert_eq!(live.rotors.len(), moving);
        assert!(!live.land.points.is_empty());
        board.ruins = vec![true; board.map.site_count()];
        let mut damaged = Geometry::default();
        board.landmarks(&mut damaged);
        assert!(damaged.rotors.is_empty());
        assert!(!damaged.land.points.is_empty());
        assert!(damaged.fire.points.is_empty());
    }
}

impl Board {
    pub(super) fn landmarks(&self, geo: &mut Geometry) {
        let sites = self.map.landmarks();
        let first = self.map.site_count() - sites.len();
        for (id, site) in (first..).zip(sites) {
            let centre = Vec2::from(site.centre) / METRES;
            if self.draw_ruin(&mut geo.land, centre) {
                continue;
            }
            let half = Vec2::from(site.size) * 0.5 / METRES;
            let height = site.height / METRES;
            let base = self.map.roof_elevations(id).unwrap()[1] / self.scale - height;
            landmarks::draw(geo, site.kind, centre, half, base, height, self.id);
            if let Some(turning) = signals::Rotor::on_roof(site.kind, centre, half, base, height) {
                geo.rotors.push(turning);
            }
        }
    }
    pub(super) fn courtyards(&self, geo: &mut Geometry) {
        for site in self.map.landmarks() {
            let centre = Vec2::from(site.centre);
            if self.id == maps::airfield::BOARD && maps::airfield::outside(site.centre) <= 0. {
                continue;
            }
            let (edge, paving, margin) = match site.kind {
                Wall | SignalTower | Spire | Keep | Bastion | Nave | BellTower => {
                    (0x756956, 0xa19377, 6.)
                }
                Headframe | Crusher => (0x534439, 0x796453, 17.),
                MarketHall | FishHall => (0x776156, 0xb09980, 11.),
                _ if self.id == 3 => (0x5a6067, 0x85868a, 16.),
                _ => (0x625950, 0x8d8376, 12.),
            };
            let size = Vec2::from(site.size);
            let rect = |pad: f32| {
                [Vec2::ONE, vec2(1., -1.), Vec2::NEG_ONE, vec2(-1., 1.)]
                    .map(|axis| (centre + axis * (0.5 * size + pad)) / METRES)
            };
            self.drape(&mut geo.land, rect(margin), 0.151, edge);
            self.drape(&mut geo.land, rect(margin - 1.8), 0.166, paving);
            self.landmark_frontage(geo, site);
        }
        if self.id == maps::airfield::BOARD {
            regions::airfield_lights(geo);
        }
    }
}

#[test]
fn occupied_squares_have_lit_approaches_clear_of_the_highways() {
    for id in [0, 2, 3, 4] {
        let board = Board::new(id);
        let mut geo = Geometry::default();
        board.courtyards(&mut geo);
        assert!(!geo.fire.points.is_empty(), "dark frontage on map {id}");
        for &[x, _, z] in &geo.fire.points {
            let p = vec2(x, z) * board.scale;
            assert!(
                !near_lane(board.map, p, false, 0.),
                "roadside light in highway on {id} at {p}"
            );
        }
    }
}

impl Board {
    // Small furnishings belong to the pavement, leaving all meaningful
    // cover and line of sight to the registered roofs.
    fn landmark_frontage(&self, geo: &mut Geometry, site: &maps::Landmark) {
        let centre = Vec2::from(site.centre);
        let size = Vec2::from(site.size);
        let side = if size.x >= size.y { Vec2::X } else { Vec2::Y };
        let seed = pattern(centre.as_ivec2());
        let across = side.perp() * if seed & 1 == 0 { 1. } else { -1. };
        let edge = centre + across * (size.min_element() / 2. + 7.);
        let length = size.max_element();
        let service = matches!(site.kind, Warehouse | FishHall | Terminal | Crusher);
        let market =
            site.kind == MarketHall && self.id != 0 || site.kind == FishHall && self.id == 0;
        let valid = |p: Vec2| {
            let q = p * (self.scale / METRES);
            !near_lane(self.map, q, true, 4.)
                && !near_lane(self.map, q, false, 4.)
                && !self.rail_intersects(Rect::from_center_size(q, Vec2::splat(12.)), 1.)
                && self.map.structure_at(q.into()).is_none()
        };
        let u = METRES.recip();
        for direction in [-1., 1.] {
            let pos = edge + side * direction * length * 0.49;
            if !valid(pos) || site.kind == Wall {
                continue;
            }
            let root = point(pos * u, self.surface(pos * u));
            let h = if service { 9. } else { 5. };
            geo.land.taper(
                root - Vec3::Y * u,
                0.38 * u,
                0.19 * u,
                (h + 1.) * u,
                5,
                0x34363a,
            );
            geo.fire
                .block(root + Vec3::Y * h * u, vec3(1.32, 1.08, 1.32) * u, 0xf3ac63);
            geo.land.taper(
                root + Vec3::Y * (h + 0.6) * u,
                1.02 * u,
                0.22 * u,
                0.64 * u,
                5,
                0x434042,
            );
        }
        let start = geo.land.points.len();
        let slots = (length / 17.).floor() as u32;
        for i in 0..slots {
            let key = pattern(ivec2(seed as i32, i as i32));
            let pos = edge + side * ((i as f32 + 0.5) * 17. - (slots as f32 * 8.5));
            if !valid(pos) || byte(key, 0) < 0.19 {
                continue;
            }
            let p = pos * u;
            let y = self.surface(p);
            let block = |geo: &mut Geometry, [x, h, d]: [f32; 3], [w, b, l]: [f32; 3], colour| {
                let at = point(p + (side * x + across * d) * u, y + h * u);
                geo.land
                    .block(at, point((side * w + across * l).abs(), b) * u, colour);
            };
            if market {
                // Open striped awnings, trestle tables and crates of goods.
                let ink = [0xb54832, 0xe09838, 0x507e86, 0x448268][key as usize % 4];
                for x in [-5., 5.] {
                    block(geo, [x, 1., 0.], [0.35, 6.4, 0.42], 0x684835);
                }
                for j in -2..=2 {
                    block(
                        geo,
                        [j as f32 * 2.52, 4.23, 0.],
                        [2.52, 0.42, 6.],
                        if j % 2 == 0 { ink } else { 0xe8d8b5 },
                    );
                }
                block(geo, [0., 0.35, 0.], [10., 2., 2.6], 0x936041);
                block(geo, [-3., 1.68, 0.], [3., 0.8, 1.8], 0xd0883b);
            } else if service {
                let colour = [0x85503f, 0x546c70, 0x996129, 0x536259, 0x735043][key as usize % 5];
                // The industrial edge has staggered pallets, bolted crates
                // and low ore stockpiles, cleared at the service entrance.
                if self.id == 2 {
                    geo.land.taper(
                        point(p, y - u),
                        7.2 * u,
                        2.2 * u,
                        (4. + byte(key, 2) * 3.) * u,
                        7,
                        colour,
                    );
                } else {
                    let length = if i % 3 == 0 { 6. } else { 11. };
                    block(geo, [0., 0., 0.], [length, 5., 4.], colour);
                    for x in [-0.32, 0.32] {
                        block(geo, [x * length, 2.54, 0.], [0.45, 0.18, 4.1], 0xbfaa8c);
                    }
                }
            } else if matches!(site.kind, Keep | Nave | Wall | Bastion | MarketHall) {
                // Formal clipped planting follows the walls and terrain.
                block(geo, [0., -0.4, 0.], [15., 3.2, 3.9], 0x766b55);
                block(geo, [0., 1.45, 0.], [14.7, 1.55, 3.7], 0x496034);
                geo.land.taper(
                    point(p, y + u),
                    2.4 * u,
                    0.46 * u,
                    (3.5 + byte(key, 1) * 3.) * u,
                    6,
                    0x3a5537,
                );
            }
        }
        geo.land.architecture(start, self.id);
    }
}
