//! Surveyed street trees use the same lot orientation and variant as
//! the adjoining building. Centres use the district coordinate system.
use super::*;

impl Plot {
    pub fn garden(&self, p: Vec2, lot: Vec2, scale: f32, mut emit: impl FnMut(Vec2, f32)) {
        let u = scale.recip();
        let h = lot * 0.5;
        let v = self.variant;
        // Keep the planting clear of building corners and the adjoining
        // lots. A vehicle turning the corner needs room on either side.
        let mut plant = |q: Vec2, height: f32| {
            let clear =
                |centre: Vec2, size: Vec2| ((q - centre).abs() - size * 0.5).max_element() > 5. * u;
            if !clear(self.centre, self.footprint) || (q - p).abs().cmpgt(h - 4. * u).any() {
                return;
            }
            let mut free = true;
            self.outbuildings(p, lot, scale, |shed| {
                free &= clear(shed.centre, shed.footprint)
            });
            if free {
                emit(q, height);
            }
        };
        if matches!(self.kind, b'h' | b'o' | b'k') {
            let orient = |x, y| {
                if lot.y > lot.x {
                    vec2(y, x)
                } else {
                    vec2(x, y)
                }
            };
            let edge = orient(h.x, h.y);
            let side = edge.x - orient(self.footprint.x, self.footprint.y).x * 0.5;
            for sign in [-1., 1.] {
                for j in [-0.82, -0.35, 0.12, 0.7] {
                    plant(
                        p + orient(sign * (edge.x - 5. * u), (edge.y - 5. * u) * j),
                        15.,
                    );
                }
                if self.kind != b'o' && side >= 34. * u {
                    let count = (side * scale * 0.71 / 15.).floor() as usize;
                    for j in 0..count {
                        let x = sign * (edge.x - side * 0.5)
                            + (j as f32 - (count - 1) as f32 * 0.5) * 15. * u;
                        plant(p + orient(x, edge.y * 0.37), 14. + (j % 3) as f32 * 3.);
                    }
                }
            }
        } else if matches!(self.kind, b'b' | b'c') {
            let side = if v & 1 == 0 { 1. } else { -1. };
            let corner = p + vec2(side * (h.x - 8. * u), h.y - 8. * u);
            for i in 0..(2 + v % 3) {
                let q = corner - Vec2::Y * i as f32 * 9. * u;
                plant(q, 10. + ((v + i * 3) % 8) as f32);
            }
        }
    }
}

impl Block {
    pub fn trees(&self, scale: f32, seed: usize, mut emit: impl FnMut(Vec2, f32)) {
        let p = self.centre;
        let u = scale.recip();
        let h = self.size * 0.5;
        match self.kind {
            b'a' => {
                for sign in [-1., 1.] {
                    for n in -4..=4 {
                        if n != 0 {
                            let delta =
                                vec2(sign * (h.x - 11. * u), (h.y - 16. * u) * n as f32 * 0.25);
                            emit(p + delta, 13. + (n + 4) as f32 * 0.65);
                        }
                    }
                }
            }
            b'+' => {
                let r = (h - 7. * u) * 0.94;
                for sign in [-1., 1.] {
                    for i in 0..=8 {
                        // Keep the east-west entrance to the garrison open.
                        if i == 4 {
                            continue;
                        }
                        let z = (i as f32 - 4.) / 5. * r.y;
                        emit(
                            p + vec2(sign * (r.x - 7. * u), z),
                            13. + (i % 4) as f32 * 3.,
                        );
                        if z.abs() > 55. * u {
                            emit(p + vec2(sign * 29. * u, z), 16. + (i % 3) as f32 * 2.);
                        }
                    }
                }
            }
            b'p' => {
                let h = h - 13. * u;
                if !seed.is_multiple_of(3) {
                    for i in 0..20 {
                        let angle = std::f32::consts::TAU * i as f32 / 20.;
                        let offset = vec2(angle.cos(), -angle.sin()) * h;
                        if seed % 3 != 1 {
                            emit(
                                p + offset * (0.13 + (i % 4) as f32 * 0.08),
                                18. + (i % 5) as f32,
                            );
                        }
                        if i % 5 != 0 {
                            emit(p + offset * 0.82, 13. + (i % 3) as f32 * 3.);
                        }
                    }
                } else {
                    for side in [-1., 1.] {
                        for j in -4..=4 {
                            if j == 0 {
                                continue;
                            }
                            let t = j as f32 * 0.22;
                            let height = 13. + ((seed + (j + 4) as usize) % 5) as f32 * 2.;
                            emit(p + vec2(h.x * side * 0.88, h.y * t), height);
                            emit(p + vec2(h.x * t, h.y * side * 0.58), height - 2.);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl Map {
    pub(in crate::maps) fn visit_street_trees(
        &self,
        index: usize,
        mut emit: impl FnMut(Vec2, f32),
    ) {
        let districts = self.districts(index);
        let scale = districts.scale;
        let mut tree = |p: Vec2, h: f32| emit(p * scale, h);
        for id in 0..self.buildings.len() {
            let layout = districts.layout(id);
            for (i, block) in layout.blocks.iter().chain(&layout.suburbs).enumerate() {
                let seed = id * 41 + i;
                block.trees(scale, seed, &mut tree);
                block.plots(scale, seed, |p, lot, plot| {
                    plot.garden(p, lot, scale, &mut tree)
                });
            }
        }
    }
}
