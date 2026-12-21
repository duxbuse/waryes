//! Fallow strips and grazing land follow the real road frontage. These
//! colour the soil only. Walls, trees and crops belong to surveyed farms.
use super::*;
use woods::{byte, pattern};

impl Board {
    pub(super) fn meadows(&self, land: &mut Batch) {
        let palette = match self.id {
            0 => [0x687744, 0x7e7952, 0x617453, 0x8b8254],
            1 => [0x735e51, 0x706952, 0x5c6555, 0x796f60],
            2 => [0x886848, 0x997442, 0x735f46, 0xa17a54],
            3 => [0x687877, 0x839595, 0x657876, 0x808c88],
            _ => [0x758051, 0x8e854e, 0x5e7952, 0x97794e],
        };
        for &edge in self.map.roads.iter().chain(&self.map.secondary_roads) {
            let [a, b] = edge.map(|v| Vec2::from(v) / self.scale);
            let length = a.distance(b);
            if length < 1.6 {
                continue;
            }
            let along = (b - a) / length;
            let n = (length / 0.57).round() as i32;
            let origin = (a * 100.).round().as_ivec2();
            for side in [-1, 1] {
                let normal = along.perp() * side as f32;
                let at = |i: i32| {
                    let seed = pattern(origin + ivec2(side, i));
                    let x = length * (i as f32 + 0.45 * (byte(seed, 1) - 0.5)) / n as f32;
                    let front = a + along * x + normal * (0.14 + 0.06 * byte(seed, 0));
                    let depth = 0.48 + 0.41 * byte(seed, 2);
                    let back = front + normal * depth + along * (0.25 * byte(seed, 3) - 0.125);
                    (front, back)
                };
                for i in 1..n - 1 {
                    let patch = pattern(origin + ivec2(i / 5, side * 137));
                    if byte(patch, 2) < 0.51 {
                        continue;
                    }
                    let seed = pattern(origin + ivec2(i, side * 389));
                    if byte(seed, 1) < 0.08 {
                        continue;
                    }
                    let (p, q) = at(i);
                    let (s, r) = at(i + 1);
                    let gap = along * (0.005 + 0.012 * byte(seed, 0));
                    // Neighbouring holdings share a headland. Vary their
                    // depth in groups rather than lining the entire highway.
                    let rows = 1 + (byte(patch, 0) * 1.9 + byte(seed, 3) * 0.8) as usize;
                    let mut front = [p + gap, s - gap];
                    let mut back = [q + gap, r - gap];
                    let step = normal * (0.42 + byte(patch, 1) * 0.4);
                    for j in 0..rows {
                        let corners = [front[0], back[0], back[1], front[1]];
                        if !self.meadow_fits(corners) {
                            break;
                        }
                        let colour = pattern(ivec2(seed as i32, j as i32));
                        let base = palette[(colour >> 24) as usize % 4];
                        let centre = (front[0] + back[1]) * 0.5;
                        let exposure = self.exposure(centre, self.surface(centre));
                        let shade = mix(base, self.paint.floor[0], 0.12 + 0.27 * byte(patch, 1));
                        self.drape(
                            land,
                            corners,
                            0.045,
                            tint(shade, exposure * (0.86 + 0.30 * byte(colour, 2))),
                        );
                        front = back.map(|v| v + normal * 0.018);
                        back = back.map(|v| v + step);
                    }
                }
            }
        }
    }

    fn meadow_fits(&self, [a, b, c, d]: [Vec2; 4]) -> bool {
        let mid = (a + b + c + d) * 0.25;
        let height = self.surface(mid);
        let verge = self.scale * 0.145;
        if self.district_near(mid * self.scale, self.scale * 0.6)
            || self.map.park_at(self.pos(mid)).is_some()
        {
            return false;
        }
        // Sample across the strip, leaving a continuous verge beside any
        // intersecting road. Do not plant on rock faces or in woodland.
        for i in 0..=4 {
            let t = i as f32 * 0.25;
            let (l, r) = (a.lerp(b, t), d.lerp(c, t));
            for j in 0..=4 {
                let p = l.lerp(r, j as f32 * 0.25);
                let metres = p * self.scale;
                if p.abs().max_element() > 49.9
                    || self.shore(p) < 0.2
                    || self.map.cover(metres.into()) > maps::WOODLAND_THRESHOLD
                    || (self.surface(p) - height).abs() > 0.105
                    || near_lane(self.map, metres, false, verge)
                    || near_lane(self.map, metres, true, verge)
                {
                    return false;
                }
            }
        }
        true
    }
}

#[test]
fn roadside_meadows_hug_open_land_without_blanketing_the_whole_map() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut mesh = Batch::default();
        b.meadows(&mut mesh);
        let mut area = 0.;
        for &[a, b1, c] in mesh.points.as_chunks::<3>().0 {
            let [p, q, r] = [a, b1, c].map(|v| Vec3::from(v).xz());
            let mid = (p + q + r) / 3.;
            assert!(b.shore(mid) > 0. && b.map.cover(b.pos(mid)) < 0.24);
            assert!(!near_lane(b.map, mid * b.scale, false, 0.));
            assert!(!near_lane(b.map, mid * b.scale, true, 0.));
            area += (q - p).perp_dot(r - p).abs() * 0.5;
            for [x, y, z] in [a, b1, c] {
                let h = (y - b.surface(vec2(x, z))) * b.scale;
                assert!((0.0..0.1).contains(&h), "lift {h}");
            }
        }
        println!(
            "{}: {:.2}% meadow, {} triangles",
            b.map.name,
            area / 100.,
            mesh.points.len() / 3
        );
        assert!((35.0..1000.).contains(&area));
        assert!(mesh.points.len() / 3 < 80_000);
    }
}
