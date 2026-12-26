//! Flat scorch marks for non-excavating hits. Only the authoritative
//! terrain mesh cuts the ground or creates a raised rim.
use super::*;

impl Painter<'_> {
    pub(super) fn crater(&mut self, pos: Point, radius: f32, seed: f32) {
        let metre = self.g.scale();
        let pixels = radius * metre / self.pixel;
        if pixels < 0.65 {
            return;
        }
        let origin = Vec2::from(pos);
        let map = self.g.map();
        // Street paint rises to 0.58 m, pasture to 0.045 m. Keep these
        // faces on the terrain so a tank passing over them occludes them.
        let lift = vehicle_lift(self.g, origin);
        let paved = lift > 0.
            || terrain::near_lane(map, origin, false, radius)
            || terrain::near_lane(map, origin, true, radius);
        let base = if paved { lift.max(0.4) + 0.24 } else { 0.10 } + seed * 0.03;
        let point = |offset: Vec2, rise: f32| {
            let p = origin + offset * radius;
            vec3(p.x, map.height(p.into()) + base + rise, p.y) * metre
        };
        let soil = if paved {
            vec3(0.097, 0.089, 0.088)
        } else {
            vec3(0.146, 0.095, 0.059)
        };
        let soot = vec3(0.012, 0.010, 0.009);
        let centre = point(Vec2::ZERO, 0.);
        let steps = if pixels < 3. {
            7
        } else if pixels < 10. {
            12
        } else {
            24
        };
        let spoke = |i: usize| {
            let n = (i % steps) as f32;
            let dir = Vec2::from_angle((seed + n / steps as f32) * std::f32::consts::TAU);
            let grain = ((seed + 0.72) * (n * n * 0.37 + n + 1.)).fract();
            let ray = dir * (0.89 + grain * 0.21);
            (ray, grain)
        };
        let mut prev = spoke(0);
        for i in 1..=steps {
            let (a, f) = prev;
            let (b, g) = spoke(i);
            prev = (b, g);
            if pixels < 3. {
                self.ink
                    .tri(centre, point(a, 0.), point(b, 0.), soot * (1. + f));
                continue;
            }
            let left = point(a * (0.38 + f * 0.3), 0.);
            let right = point(b * (0.38 + g * 0.3), 0.);
            let edge = soil * (0.28 + f * 0.34);
            self.ink.tri(centre, left, right, soot * (1. + f));
            self.ink.tri(left, point(a, 0.), right, edge);
            self.ink.tri(right, point(a, 0.), point(b, 0.), edge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertices(g: &Game, pos: Point, seed: f32) -> Vec<[f32; 3]> {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(g, &mut mesh);
        painter.crater(pos, 5., seed);
        painter.ink.finish(&mut mesh);
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .to_vec()
    }

    #[test]
    fn blast_marks_follow_the_land_and_clear_the_highway_stripes() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.zoom = g.zoom_for_width(160.);
        for (pos, low, high) in [([-2200., 0.], 0.58, 1.12), ([-3480., 812.], 0.045, 0.65)] {
            let close = vertices(&g, pos, 0.317);
            assert!(!close.is_empty());
            assert!(close.iter().all(|&v| {
                let p = Vec3::from(v);
                let offset = (p.y - terrain::surface(&g, p.xz())) / g.scale();
                (low..high).contains(&offset)
            }));
            g.yaw += 1.1;
            assert_eq!(close, vertices(&g, pos, 0.317));
            assert_ne!(close, vertices(&g, pos, 0.531));
            g.zoom = g.zoom_for_width(3000.);
            let far = vertices(&g, pos, 0.317);
            assert!(!far.is_empty() && far.len() < close.len());
            g.zoom = g.zoom_for_width(160.);
        }
    }
}
