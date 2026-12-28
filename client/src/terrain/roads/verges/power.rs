//! Stream each pole with the span arriving at it. The last span of
//! a run ends in a stayed pole, with the stay outside the road.
use super::*;
use industry::beam;

impl Verge {
    pub(super) fn power_line(&self, b: &Board, mesh: &mut Batch) {
        let offset = if matches!(b.id, maps::airfield::BOARD | 2) {
            23.
        } else {
            9.
        };
        let root = |x| {
            let p = self.at(x * self.half, offset);
            let world = p * b.scale;
            (b.clear_roadside(p, 2.1 * U)
                && !b.rail_intersects(Rect::from_center_size(world, Vec2::ZERO), 6.)
                && b.map.structure_at(world.into()).is_none()
                && b.shore(p) >= 0.07
                && !regions::prepared(b.id, p))
            .then(|| point(p, b.surface(p)))
        };
        let previous = self.neighbours[0] == Some(Role::Cable);
        let next = self.neighbours[1] == Some(Role::Cable);
        let poles = [
            if previous { root(-1.22) } else { None },
            root(-0.78),
            root(0.),
            root(0.78),
            if next { root(1.22) } else { None },
        ];
        let up = Vec3::Y * U;
        // The wire ribbons must face up on *either* side of the road.
        let cross = point(self.along.perp(), 0.) * U;
        for (i, &[prev, pole, next]) in poles.array_windows().enumerate() {
            let Some(base) = pole else { continue };
            let arm = base + up * 13.;
            mesh.taper(base - up, 0.53 * U, 0.27 * U, 15. * U, 5, TIMBER);
            beam(
                mesh,
                (arm - cross * 2.) * METRES,
                (arm + cross * 2.) * METRES,
                0.35,
                0.54,
                TIMBER,
            );
            for k in [-1.65, 1.65] {
                let top = arm + cross * k + up * 0.81;
                mesh.block(top - up * 0.26, vec3(0.44, 0.64, 0.44) * U, 0x98b5ac);
                if let Some(last) = prev {
                    let from = last + cross * k + up * 13.81;
                    let length = last.distance(base) * METRES;
                    let mut p = from;
                    for i in 1..=5 {
                        let t = i as f32 * 0.2;
                        let q = from.lerp(top, t) - up * (length * 0.15 * t * (1. - t));
                        let span = cross * 0.085;
                        mesh.quad(p - span, p + span, q + span, q - span, 0x332e2c);
                        p = q;
                    }
                }
            }
            if i == 1 && self.key & 1 == 0 {
                let box_at = arm + cross * 1.08 - up * 2.25;
                mesh.taper(box_at, 0.78 * U, 0.78 * U, 1.95 * U, 7, 0x687573);
            }
            if prev.is_none() != next.is_none() {
                let dir = if prev.is_none() { -1. } else { 1. };
                let q = base.xz() + (self.along * dir * 5. + self.out * 1.35) * U;
                if b.clear_roadside(q, U) && b.shore(q) > 0.07 {
                    let foot = point(q, b.surface(q)) * METRES;
                    let top = (arm - up) * METRES;
                    beam(mesh, foot, top, 0.14, 0.14, IRON);
                    beam(mesh, foot, foot.lerp(top, 0.25), 0.32, 0.32, 0xc69c57);
                }
            }
        }
    }
}
