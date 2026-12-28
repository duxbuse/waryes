//! Farm fixtures share the track's survey points. The gate, work site
//! and drive shape vary independently along each stretch of road.
use super::*;
use industry::beam;

impl Verge {
    // Both runs of fence stop against the outside of the gateposts.
    pub(super) fn field_fence(&self, b: &Board, mesh: &mut Batch, span: f32, style: Fence) {
        for sign in [-1., 1.] {
            let edge = self.at(self.gate() + sign * 4.95, 13.);
            b.fence(
                mesh,
                [edge, self.at(span * sign, 13.)],
                style,
                self.key,
                None,
            );
        }
    }

    pub(super) fn entrance(&self, b: &Board, mesh: &mut Batch, bend: f32) {
        let gate = self.gate();
        let ground = |x, d| {
            let p = self.at(gate + x, d);
            point(p, b.surface(p)) * METRES
        };
        let up = Vec3::Y;
        let style = (self.key >> 16) % 3;
        for side in [-1., 1.] {
            if style == 0 {
                // Low stone piers with broad coping slabs and splayed cheeks.
                let foot = ground(side * 4., 13.);
                let tip = ground(side * 5.75, 9.6);
                beam(
                    mesh,
                    foot + up * 0.73,
                    tip + up * 0.36,
                    1.24,
                    1.25,
                    0x81725c,
                );
                beam(mesh, foot + up * 1.4, tip + up, 1.37, 0.21, 0xb9aa87);
                mesh.taper(
                    (foot - up * 0.2) * U,
                    0.9 * U,
                    0.74 * U,
                    2.6 * U,
                    6,
                    0x978569,
                );
                mesh.taper(
                    (foot + up * 2.4) * U,
                    0.97 * U,
                    0.71 * U,
                    0.34 * U,
                    6,
                    0xd0bd96,
                );
                continue;
            }
            let x = side * 4.36;
            let foot = ground(x, 13.);
            mesh.taper(foot * U, 0.43 * U, 0.36 * U, 2.64 * U, 5, TIMBER);
            if style == 1 {
                mesh.taper(
                    (foot + up * 2.64) * U,
                    0.46 * U,
                    0.37 * U,
                    0.41 * U,
                    5,
                    0xddd2a4,
                );
            } else if (bend - gate) * side <= 0. {
                // Swing a braced leaf away from the inside of the turn.
                let tip = ground(x + side * 1.2, 20.7);
                let wood = 0xb48f5e;
                for h in [0.55, 1.29, 2.03] {
                    beam(mesh, foot + up * h, tip + up * h, 0.23, 0.23, wood);
                }
                beam(mesh, tip + up * 0.42, tip + up * 2.15, 0.25, 0.25, TIMBER);
                beam(mesh, foot + up * 0.55, tip + up * 2.03, 0.25, 0.23, TIMBER);
            }
        }
    }

    pub(super) fn destination(&self, b: &Board, mesh: &mut Batch, end: Vec2, dir: Vec2) {
        let key = self.key.rotate_left(13);
        let base = point(end, b.surface(end)) * METRES;
        let across = point(dir.perp(), 0.);
        let up = Vec3::Y;
        let forward = point(dir, 0.);
        match (self.key >> 4) % 5 {
            0 => b.hay_cart(mesh, end, dir),
            1 if b.id != 2 => {
                // Three hive stands, each with a projecting landing board,
                // dark entrance and weatherproof lid.
                let paint = [0xe0c379, 0x97aead, 0xd1c6a4];
                for (i, colour) in paint.into_iter().enumerate() {
                    let x = (i as f32 - 1.) * 3.2;
                    let offset = if i == 1 { 1.1 } else { 0. };
                    let p = end + (dir.perp() * x + dir * offset) * U;
                    let foot = point(p, b.surface(p)) * METRES;
                    let h = if i == 1 { 2.75 } else { 2.1 };
                    let mut box_at = |y, d, w, l, height, ink| {
                        let at = foot + forward * d + up * y;
                        beam(mesh, at - across * w, at + across * w, l, height, ink);
                    };
                    box_at(0.18, 0., 0.88, 1.55, 0.67, TIMBER);
                    box_at(0.57, -0.29, 1.1, 2.44, 0.16, IRON);
                    box_at((h + 0.65) * 0.5, 0., 1., 2., h - 0.65, colour);
                    box_at(h + 0.14, 0., 1.18, 2.32, 0.28, 0xe3d9ba);
                }
            }
            2 => {
                // A striped canvas canopy shades two bins of orchard produce.
                for sign in [-1., 1.] {
                    let p = base + across * (sign * 3.3);
                    beam(mesh, p - up * 0.4, p + up * 4.1, 0.36, 0.36, TIMBER);
                    let bin = base + across * (sign * 1.48);
                    beam(
                        mesh,
                        bin + up * 0.64 - across * 1.3,
                        bin + up * 0.64 + across * 1.3,
                        2.56,
                        2.,
                        0x96623c,
                    );
                    let fruit = if sign < 0. { 0xbb5635 } else { 0xc9a549 };
                    mesh.taper(
                        (bin + up * 1.64) * U,
                        1.23 * U,
                        0.47 * U,
                        0.37 * U,
                        7,
                        fruit,
                    );
                }
                for i in -2..=2 {
                    let p = base + across * (1.6 * i as f32);
                    let colour = if i % 2 == 0 { 0x775c4a } else { 0xc5aa7e };
                    beam(
                        mesh,
                        p + up * 3.47 - forward * 2.6,
                        p + up * 4.57 + forward * 1.85,
                        1.6,
                        0.21,
                        colour,
                    );
                }
            }
            3 => {
                // Stagger the sawn ends on a pair of skids.
                let axis = point(self.along, 0.);
                let out = point(self.out, 0.);
                for sign in [-1., 1.] {
                    let p = base + axis * sign * 2.6 + Vec3::Y * 0.3;
                    beam(mesh, p - out * 2.9, p + out * 2.9, 0.68, 1., TIMBER);
                }
                for course in 0..3 {
                    for j in 0..(5 - course) {
                        let h = pattern(ivec2(key as i32, course * 5 + j));
                        let p = base
                            + Vec3::Y * (1.28 + course as f32 * 0.96)
                            + out * (j as f32 - 2. + course as f32 * 0.5);
                        beam(
                            mesh,
                            p - axis * (3.7 + byte(h, 0)),
                            p + axis * (3.9 + byte(h, 1)),
                            0.95,
                            0.94,
                            tint(0xa3794c, 0.74 + byte(h, 2) * 0.41),
                        );
                    }
                }
            }
            _ => {
                let base = base * U;
                let iron = if b.id == 4 { 0x8e7853 } else { 0x67615a };
                let top = 0x435b62;
                mesh.taper(
                    base - Vec3::Y * 0.2 * U,
                    3.35 * U,
                    3.15 * U,
                    1.85 * U,
                    11,
                    iron,
                );
                mesh.taper(
                    base + Vec3::Y * 1.65 * U,
                    3.1 * U,
                    3.32 * U,
                    0.23 * U,
                    11,
                    0xb5a686,
                );
                mesh.taper(
                    base + Vec3::Y * 1.88 * U,
                    2.83 * U,
                    2.92 * U,
                    0.08 * U,
                    11,
                    top,
                );
                let pump = base + point(self.out, 0.) * 3.2 * U;
                mesh.taper(pump, 0.4 * U, 0.29 * U, 3.3 * U, 5, IRON);
                mesh.block(pump + Vec3::Y * 3.24 * U, Vec3::splat(0.96 * U), 0xab613a);
            }
        }
    }
}
