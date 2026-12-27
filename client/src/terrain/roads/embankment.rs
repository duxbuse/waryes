//! Weathered concrete, stone and drainage detail on the passable causeways.
use super::*;

struct Finish {
    stone: u32,
    apron: u32,
    grit: u32,
}

fn finish(board: usize, p: Vec2) -> Finish {
    // Dressed limestone at the weir, cinders at the railway, salt at the jetty.
    let (stone, apron, grit) = match board {
        0 if p.y < -10. => (0x8f8975, 0x777667, 0xb2a384),
        0 if p.y > 10. => (0x677877, 0x727e7e, 0xb0a180),
        0 => (0x746f68, 0x605f61, 0x9a7555),
        1 if p.y > 20. => (0x766c61, 0x78726a, 0xa0775e),
        1 => (0x6b6667, 0x565459, 0x9a6e59),
        2 => (0x796356, 0x584e4c, 0xb0794d),
        3 if p.y < 0. => (0xa4adb1, 0x778592, 0xcbcfd0),
        3 => (0x73818b, 0x5b666e, 0x9c9481),
        _ => (0x827869, 0x736f67, 0xb19e73),
    };
    Finish { stone, apron, grit }
}

impl Board {
    // Continue the carriageway over the water at full scale. The two
    // shoulders share the navigation width, including the coping stones.
    pub(super) fn embankment(&self, land: &mut Batch, p: Vec2, q: Vec2) {
        let mid = p.midpoint(q);
        if self.shore(mid) > 0.35 {
            return;
        }
        let Finish { stone, apron, grit } = finish(self.id, mid);
        let along = (q - p).normalize() / water::METRES;
        let edge = maps::BRIDGE_WIDTH * 0.5 - 0.01;
        let u = self.scale.recip();
        let distance = p.distance(q) * water::METRES;
        let start = land.points.len();
        for sign in [-1., 1.] {
            let n = along.perp() * sign;
            let at = |x: f32, z: f32| p + along * x + n * z;
            let span = |l, r| [at(0., l), at(distance, l), at(distance, r), at(0., r)];
            // Continue the footway behind the shoulder. A darker joint
            // and drain run into the approach where the barrier ends.
            self.drape(land, span(PAVEMENT * 0.5, edge), 0.29, stone);
            self.drape(land, span(11., 11.37), 0.34, apron);
            self.drape(land, span(11.37, 11.64), 0.35, grit);
            let rail = edge - 0.74;
            let section = |x, z, h| {
                let xy = at(x, z);
                point(xy, self.surface(xy) + h * u)
            };
            // Beams, shadowed inner faces and a cap wide enough to
            // survive the sector mip. Sink the footing below wave level.
            let mut face = |l, y, r, h, colour| {
                let [a, b, c, d] = [
                    section(0., l, y),
                    section(distance, l, y),
                    section(distance, r, h),
                    section(0., r, h),
                ];
                if sign > 0. {
                    land.quad(d, c, b, a, colour);
                } else {
                    land.quad(a, b, c, d, colour);
                }
            };
            face(rail, 0.26, rail, 2.45, tint(apron, 0.72));
            face(rail, 2.45, edge, 2.45, tint(stone, 1.16));
            face(edge, 2.45, edge, -1.1, apron);
            face(edge, -1.1, edge, -7.2, tint(apron, 0.66));
            // Cap the end of each independent section on slopes.
            for x in [0., distance] {
                let [a, b, c, d] = [
                    section(x, rail, 0.),
                    section(x, edge, 0.),
                    section(x, edge, 2.45),
                    section(x, rail, 2.45),
                ];
                if (sign > 0.) == (x == 0.) {
                    land.quad(a, b, c, d, stone);
                } else {
                    land.quad(d, c, b, a, stone);
                }
            }
            let steps = (distance / 19.).round().max(1.) as usize;
            for i in 0..steps {
                let t = (i as f32 + 0.5) * distance / steps as f32;
                self.drape(
                    land,
                    [
                        at(t - 0.16, 11.6),
                        at(t + 0.16, 11.6),
                        at(t + 0.16, rail),
                        at(t - 0.16, rail),
                    ],
                    0.365,
                    tint(apron, 0.74),
                );
                if i % 2 == 0 {
                    self.drape(
                        land,
                        [
                            at(t - 0.8, 11.),
                            at(t + 0.8, 11.),
                            at(t + 0.8, 11.4),
                            at(t - 0.8, 11.4),
                        ],
                        0.385,
                        0x343642,
                    );
                }
            }
        }
        land.paving(start, self.id);
    }
}
