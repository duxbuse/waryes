//! The road edge is compacted grit, grading into the surrounding soil.
//! Keep the crown of the asphalt and the chart at their authored widths.
use super::*;
use water::METRES;
use woods::{byte, pattern};

impl Board {
    fn shoulder_grit(&self, key: u32) -> u32 {
        let stone = [0x887f63, 0x867666, 0x966344, 0x76787b, 0x958367][self.id];
        tint(stone, 0.85 + 0.26 * byte(key, 2))
    }

    pub(super) fn shoulders(&self, land: &mut Batch, [a, b]: [Vec2; 2], width: f32) {
        let local = width == LOCAL_PAVEMENT;
        let half = width * 0.5 / self.scale;
        let axis = (b - a).normalize();
        let length = a.distance(b) * METRES;
        let steps = (length / if local { 26. } else { 14. }).ceil() as usize;
        let start = land.points.len();
        for side in [-1., 1.] {
            let normal = axis.perp() * side;
            let section = |i| {
                let p = a.lerp(b, i as f32 / steps as f32) + normal * half;
                let seed = pattern((p * METRES).round().as_ivec2());
                // Keep both sides within the coping of a bridge.
                let reach = (1.03 + 1.85 * byte(seed, 0)) * if local { 0.68 } else { 1. };
                let q = p + normal * (reach / METRES);
                (p, q, reach, self.shoulder_grit(seed), self.rim_colour(q))
            };
            let mut prev = section(0);
            for i in 1..=steps {
                let next = section(i);
                let (l, r, w, grit, soil) = prev;
                let (x, y, z, stone, outer) = next;
                let distance = (x - l).dot(axis);
                self.drape_surface([l, r, y, x], if local { 0.133 } else { 0.144 }, |tri| {
                    let shade = tri.map(|p| {
                        let d = p.xz() - l;
                        let t = (d.dot(axis) / distance).clamp(0., 1.);
                        let s = d.dot(normal) * METRES / (w + (z - w) * t);
                        (
                            mix(mix(grit, stone, t), mix(soil, outer, t), blend(s)),
                            (1. - s).clamp(0., 1.),
                        )
                    });
                    let [a, b, c] = tri;
                    let normal = (b - a).cross(c - a).normalize_or_zero();
                    if normal != Vec3::ZERO {
                        land.shaded_tri_alpha(
                            tri,
                            shade.map(|v| v.0),
                            [normal; 3],
                            shade.map(|v| v.1),
                        );
                    }
                });
                prev = next;
            }
        }
        // Winter street paving accumulates snow like poured concrete.
        // A ploughed shoulder instead carries the same grain as its bank.
        land.gravel(start, self.id);
    }

    // Fill the outside of bends with a matching fan. Keep it just below
    // each straight run so it cannot cover the wheel marks or stop lines.
    pub(super) fn bend_caps(
        &self,
        land: &mut Batch,
        lane: [Vec2; 2],
        width: f32,
        h: f32,
        paint: u32,
    ) {
        let radius = width * 0.5 / self.scale;
        let edge = if width == LOCAL_PAVEMENT { 1.44 } else { 2.24 } / METRES;
        for p in lane {
            let start = land.points.len();
            self.road_cap(land, p, width * 0.5, h, paint);
            land.paving(start, self.id);
            let start = land.points.len();
            let grit = self.shoulder_grit(pattern((p * METRES).as_ivec2()));
            let soil = self.rim_colour(p);
            let ring = |i| {
                let n = Vec2::from_angle(-std::f32::consts::TAU * i as f32 / 12.);
                [radius, radius + edge].map(|d| {
                    let q = p + n * d;
                    point(q, self.surface(q) + 0.13 / self.scale)
                })
            };
            for i in 0..12 {
                let [a, b] = ring(i);
                let [c, d] = ring(i + 1);
                land.gradient(c, a, b, d, grit, soil);
            }
            land.gravel(start, self.id);
        }
    }
}

#[test]
fn a_gravel_shoulder_does_not_pave_over_an_entering_farm_track() {
    let board = Board::new(0);
    let mut land = Batch::default();
    board.shoulders(
        &mut land,
        [vec2(-34., -23.), vec2(-33., -23.)],
        highway_width(board.map),
    );
    for [x, y, z] in land.points {
        let height = (y - board.surface(vec2(x, z))) * board.scale;
        assert!(height < 0.153, "blocked apron at {height} m");
    }
}
