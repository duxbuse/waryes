//! Rural collection yards are centred on a level crossing, with a service
//! lane back to the nearest town entrance. All offsets below are metres.
use super::*;

const IRON: u32 = 0x43434c;
const TIMBER: u32 = 0x865439;
const OCHRE: u32 = 0xc28442;
const COPPER: u32 = 0x47756c;
const LIGHT: u32 = 0xffb96f;

struct Yard<'a> {
    board: &'a Board,
    stop: &'a Stop,
    toward: f32,
    kind: Settlement,
}

pub(super) fn loading(board: &Board, geo: &mut Geometry, stop: &Stop) {
    let settlement = &board.map.buildings[stop.id];
    if settlement.settlement.is_city() {
        return;
    }
    let yard = Yard {
        board,
        stop,
        toward: (settlement.pos[1] - stop.at.y).signum(),
        kind: settlement.settlement,
    };
    // Leave the existing double track visible across the access road.
    yard.strip(&mut geo.land, [0., -108., 0., 300.], 13., 0.22, 0x80775d);
    yard.strip(&mut geo.land, [0., -108., 0., 300.], 10., 0.31, 0x4a4849);
    yard.strip(&mut geo.land, [0., 19., 0., 300.], 0.55, 0.35, 0xc0a269);
    for side in [-1., 1.] {
        let (start, end) = (side * 9., side * 327.);
        yard.strip(&mut geo.land, [start, 64., end, 64.], 102., 0.17, 0x645d56);
        yard.strip(
            &mut geo.land,
            [start, -64., end, -64.],
            102.,
            0.17,
            0x514d50,
        );
        yard.strip(
            &mut geo.land,
            [0., 63., side * 307., 63.],
            10.,
            0.20,
            0x433f42,
        );
        yard.strip(
            &mut geo.land,
            [0., -52., side * 307., -52.],
            9.,
            0.20,
            0x756c62,
        );
        yard.siding(geo, side);
        yard.depot(geo, side);
        for x in [24., 144., 302.] {
            let p = yard.pos(x * side, 72.);
            if yard.clear(p, 2.) {
                let post = yard.level(p, 0.);
                let u = 1. / board.scale;
                geo.land.taper(post, 0.55 * u, 0.31 * u, 11. * u, 4, IRON);
                geo.fire
                    .block(post + Vec3::Y * 11. * u, vec3(2., 1.6, 2.) * u, LIGHT);
            }
        }
    }
}

impl Yard<'_> {
    fn pos(&self, x: f32, z: f32) -> Vec2 {
        self.stop.at + vec2(x, z * self.toward)
    }
    fn level(&self, p: Vec2, height: f32) -> Vec3 {
        let q = p / self.board.scale;
        point(q, self.board.surface(q) + height / self.board.scale)
    }
    fn clear(&self, p: Vec2, r: f32) -> bool {
        !near_lane(self.board.map, p, false, r + 2.) && !near_lane(self.board.map, p, true, r + 2.)
    }
    fn strip(&self, land: &mut Batch, [x, z, w, d]: [f32; 4], width: f32, lift: f32, paint: u32) {
        let a = self.pos(x, z);
        let b = self.pos(w, d);
        let n = (b - a).normalize().perp() * (width * 0.5);
        self.board.drape(
            land,
            [a - n, a + n, b + n, b - n].map(|p| p / self.board.scale),
            lift,
            paint,
        );
    }
    // Independent short sections follow the grade, even on a hillside.
    fn siding(&self, geo: &mut Geometry, side: f32) {
        let land = &mut geo.land;
        for [a, b] in [[[316., -10.], [208., -34.]], [[208., -34.], [23., -34.]]] {
            for (offset, width, height, paint) in [
                (0., 5.6, 0.45, 0x2e2c34),
                (-0.72, 0.22, 0.76, 0xbcae97),
                (0.72, 0.22, 0.76, 0xbcae97),
            ] {
                self.strip(
                    land,
                    [side * a[0], a[1] + offset, side * b[0], b[1] + offset],
                    width,
                    height,
                    paint,
                );
            }
        }
        let u = 1. / self.board.scale;
        for i in 0..7 {
            let p = self.pos(side * (43. + i as f32 * 23.), -34.);
            if !self.clear(p, 12.) {
                continue;
            }
            // The short wheelbases keep cars seated on the rail bed.
            for n in [-6., 6.] {
                let foot = self.level(p + Vec2::X * n, 0.);
                land.block(foot + Vec3::Y * u, vec3(4., 2., 3.7) * u, IRON);
            }
            let floor = self.level(p, 1.4);
            land.block(floor, vec3(21., 1.8, 4.4) * u, IRON);
            let paint = match self.kind {
                Settlement::Grain => 0x986446,
                Settlement::Mill => TIMBER,
                _ => [0x9e5746, 0x4b6c71, 0x948053][i % 3],
            };
            land.block(floor + Vec3::Y * 2.3 * u, vec3(19.5, 4., 4.1) * u, paint);
            land.block(
                floor + Vec3::Y * 4.4 * u,
                vec3(17., 0.4, 3.3) * u,
                tint(paint, 1.25),
            );
        }
    }

    fn depot(&self, g: &mut Geometry, side: f32) {
        let u = self.board.scale.recip();
        // Long loading platforms and three separate shed bays. The roof
        // of each bay rests on its own foundation when the land slopes.
        self.strip(
            &mut g.land,
            [side * 26., 20., side * 291., 20.],
            10.,
            0.29,
            0xb8a589,
        );
        for i in 0..3 {
            let p = self.pos(side * (69. + i as f32 * 92.), 39.);
            if !self.clear(p, 42.) || self.board.draw_ruin(&mut g.land, p / self.board.scale) {
                continue;
            }
            let base = self.platform(p, vec2(37., 12.), &mut g.land);
            let at = |x, h, z| base + vec3(x, h, z * self.toward) * u;
            let color = if side < 0. {
                COPPER
            } else {
                self.board.paint.roof
            };
            g.land
                .block(at(0., 5., 0.), vec3(67., 10., 18.) * u, 0x97816f);
            g.land
                .block(at(0., 10., 0.), vec3(71., 1.4, 22.) * u, color);
            g.land
                .block(at(0., 11., 0.), vec3(65., 1., 10.) * u, tint(color, 1.2));
            for x in [-24., -8., 8., 24.] {
                g.land.block(at(x, 3.3, 9.), vec3(9., 6.6, 0.72) * u, IRON);
                g.fire
                    .block(at(x, 7.7, 9.2), vec3(5., 0.95, 0.8) * u, LIGHT);
            }
        }
        for i in 0..3 {
            if (side < 0. && i == 0) || (side > 0. && i == 2) {
                continue;
            }
            let p = self.pos(side * (75. + i as f32 * 95.), -86.);
            if !self.clear(p, 47.) || self.board.draw_ruin(&mut g.land, p / self.board.scale) {
                continue;
            }
            let base = self.platform(p, vec2(39., 24.), &mut g.land);
            let at = |x, h, z| base + vec3(x, h, z) * u;
            match self.kind {
                Settlement::Grain => {
                    // Elevated grain gallery feeds three bins. Different
                    // bin heights distinguish the receiving and outbound ends.
                    let h = if side < 0. { 25. } else { 17. } + i as f32 * 2.;
                    for x in [-23., 0., 23.] {
                        g.land
                            .taper(at(x, 0., 0.), 10.6 * u, 10.6 * u, h * u, 10, 0x827b76);
                        g.land
                            .taper(at(x, h, 0.), 10.9 * u, 1.7 * u, 4. * u, 10, 0x4a5059);
                        g.land
                            .taper(at(x, h - 2., 0.), 10.9 * u, 10.9 * u, 0.8 * u, 10, 0x55525a);
                    }
                    g.land
                        .block(at(0., h + 4.8, 0.), vec3(52., 2., 3.) * u, IRON);
                    g.land.block(
                        at(0., (h + 10.) * 0.5, 13.),
                        vec3(9., h + 10., 7.) * u,
                        0xb18c69,
                    );
                    g.land
                        .block(at(0., h + 5., 7.), vec3(5., 3.5, 14.) * u, IRON);
                    g.fire
                        .block(at(0., h + 10.4, 13.), vec3(1.1, 1., 1.1) * u, LIGHT);
                }
                Settlement::Mill => {
                    for row in [-13., 0., 13.] {
                        for dx in [-18., 18.] {
                            g.land
                                .block(at(dx, 2.5, row), vec3(32., 5., 10.) * u, TIMBER);
                            for z in [-3., 0., 3.] {
                                g.land.block(
                                    at(dx, 5.6, row + z),
                                    vec3(31., 1.2, 2.6) * u,
                                    0xb58b61,
                                );
                            }
                        }
                    }
                }
                Settlement::Depot => {
                    // Ore bins and a low enclosed belt.
                    for x in [-20., 19.] {
                        g.land.block(at(x, 3., 0.), vec3(35., 6., 36.) * u, IRON);
                        g.land
                            .taper(at(x, 6., 0.), 16. * u, 6. * u, 8. * u, 7, 0x724e3e);
                    }
                    g.land
                        .block(at(0., 10., 0.), vec3(3., 20., 4.) * u, 0x916357);
                    g.land.block(at(0., 20., 0.), vec3(77., 3., 4.) * u, OCHRE);
                }
                _ => {
                    // Container stacks underneath a cargo gantry.
                    for k in -2..=2 {
                        let x = k as f32 * 13.;
                        for j in -1..=1 {
                            let h = if (k + j) % 2 == 0 { 5.6 } else { 2.8 };
                            let color = [TIMBER, COPPER, OCHRE][((k + j + 4) as usize + i) % 3];
                            g.land.block(
                                at(x, h * 0.5, j as f32 * 5.),
                                vec3(12., h, 4.) * u,
                                color,
                            );
                        }
                    }
                    // Two narrow rails leave the ropes clear of the bridge.
                    // The small hoist transfers boxes over the centre row.
                    for dx in [-7., 7.] {
                        let x = -13. + dx;
                        for z in [-18., 18.] {
                            g.land.block(at(x, 9., z), vec3(2., 18., 3.) * u, OCHRE);
                        }
                        g.land.block(at(x, 18., 0.), vec3(2.5, 2., 44.) * u, OCHRE);
                    }
                    for z in [-18., 18.] {
                        g.land.block(at(-13., 17., z), vec3(14., 2., 2.) * u, IRON);
                    }
                    g.cranes.push(cranes::Crane {
                        landings: [-5., 5.].map(|z| at(-13., 5.6, z)),
                        rail: base.y + 19. * u,
                        transit: base.y + 10. * u,
                        cargo: vec3(12., 2.8, 4.) * u,
                        trolley: vec3(22., 4., 5.) * u,
                    });
                }
            }
        }
    }

    fn platform(&self, p: Vec2, half: Vec2, land: &mut Batch) -> Vec3 {
        let u = self.board.scale.recip();
        let mut low = self.level(p, 0.).y;
        let mut high = low;
        for x in [-1., 0., 1.] {
            for y in [-1., 0., 1.] {
                let ground = self.level(p + half * vec2(x, y), 0.).y;
                low = low.min(ground);
                high = high.max(ground);
            }
        }
        let top = high + 1.2 * u;
        let bottom = low - u;
        land.block(
            point(p * u, (top + bottom) * 0.5),
            vec3(2. * half.x * u, top - bottom, 2. * half.y * u),
            0x615e5b,
        );
        point(p * u, top)
    }
}
#[test]
fn rural_facilities_keep_the_running_tracks_and_road_clear() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        for stop in &railway(id).stops {
            let site = &board.map.buildings[stop.id];
            let mut geo = Geometry::default();
            loading(&board, &mut geo, stop);
            if site.settlement.is_city() {
                assert!(geo.land.points.is_empty());
                continue;
            }
            assert!(
                !geo.land.points.is_empty() && !geo.fire.points.is_empty(),
                "no facilities at {}",
                site.name
            );
            let mut peak = 0_f32;
            let mut access = false;
            for &[x, y, z] in geo.land.points.iter().chain(&geo.fire.points) {
                let p = vec2(x, z);
                let metres = p * board.scale;
                let delta = (metres - stop.at).abs();
                let height = (y - board.surface(p)) * board.scale;
                assert!(height.is_finite());
                peak = peak.max(height);
                assert!(board.map.shore(metres.into()) > 0.);
                if delta.y > 299. && delta.x < 10. {
                    access = true;
                }
                if height > 0.8 {
                    assert!(
                        delta.x <= 330.1 && delta.y <= 120.1,
                        "{} oversized at {delta}",
                        site.name
                    );
                    assert!(
                        delta.x > 7.9 && delta.y >= 14.,
                        "{} blocks running line or crossing at {delta}",
                        site.name
                    );
                    assert!(
                        !near_lane(board.map, metres, true, 0.)
                            && !near_lane(board.map, metres, false, 0.),
                        "{} in a road at {delta}",
                        site.name
                    );
                }
            }
            assert!(
                access && peak > 9.,
                "{} lacks access or a goods shed",
                site.name
            );
            assert!(geo.land.points.len() < 10_000);
        }
    }
}
