//! Armour belongs to the faction irrespective of the player's team colour.
//! It fits over the common moving shoulder sockets in the same local frame.
use super::*;

pub(in crate::field) fn plates(harness: Harness, vanguard: bool, cradle: bool, paint: u32) -> Mesh {
    let mut hull = Hull::default();
    let origin = Vec3::Y * 1.2;
    hull.breastplate(origin, Quat::IDENTITY, vanguard, paint);
    for side in [-1., 1.] {
        // A launcher rests in the lowered firing-side pauldron. The
        // opposite shoulder retains its full armour and sight accessories.
        let socket = if cradle && side > 0. {
            vec3(0., -0.127, 0.016)
        } else {
            Vec3::ZERO
        };
        let shoulder = origin + Vec3::Z * side * 0.222 + socket;
        hull.shoulder_plates(shoulder, side, harness, vanguard, paint);
    }
    let mut mesh = hull.0.unwrap();
    mesh.transform_by(Transform::from_translation(-origin));
    mesh
}

impl Hull {
    pub(super) fn breastplate(&mut self, root: Vec3, turn: Quat, vanguard: bool, paint: u32) {
        for side in [-1., 1.] {
            if vanguard {
                // Two swept halves meet at a forward keel. The broad ivory
                // band follows its slope across the chest.
                let angle = turn
                    * Quat::from_rotation_y(-0.41 * side)
                    * Quat::from_rotation_x(-0.48 * side);
                let at = root + turn * vec3(0.165, -0.072, side * 0.104);
                self.armour(at, vec3(0.104, 0.166, 0.271), angle, 0.023, paint);
                self.plate(
                    at + angle * vec3(0.056, -0.018, 0.),
                    vec3(0.013, 0.038, 0.249),
                    angle,
                    BONE,
                );
                self.armour(
                    at + angle * vec3(-0.027, -0.087, 0.),
                    vec3(0.089, 0.058, 0.247),
                    angle,
                    0.014,
                    GUNMETAL,
                );
            } else {
                let at = root + turn * vec3(0.143, -0.059, side * 0.096);
                self.armour(at, vec3(0.15, 0.223, 0.184), turn, 0.015, GUNMETAL);
                self.armour(
                    at + turn * Vec3::X * 0.017,
                    vec3(0.159, 0.207, 0.18),
                    turn,
                    0.018,
                    paint,
                );
                self.plate(
                    at + turn * vec3(0.1, 0., -0.051 * side),
                    vec3(0.012, 0.205, 0.036),
                    turn,
                    BONE,
                );
                self.plate(
                    at + turn * vec3(0.045, 0.107, -0.051 * side),
                    vec3(0.107, 0.012, 0.036),
                    turn,
                    BONE,
                );
            }
        }
    }

    pub(super) fn shoulder_plates(
        &mut self,
        shoulder: Vec3,
        side: f32,
        harness: Harness,
        vanguard: bool,
        paint: u32,
    ) {
        let heavy = matches!(harness, Harness::Mechanized | Harness::Assault);
        let p = shoulder + vec3(-0.019, 0.006, 0.056 * side);
        if vanguard {
            // The three overlapping leaves splay rearward. The upper leaf
            // reads as an arrow even if the soldier faces away.
            for i in 0..3 {
                let t = i as f32;
                let level = p.y - 0.11 + t * 0.076;
                let x = p.x - 0.032 + t * 0.018;
                let span = 0.097 + 0.015 * t + if heavy { 0.047 } else { 0. };
                let point = |u: f32, v: f32| [x + u, p.z + side * v * span];
                self.prism(
                    [
                        point(0.141, -0.84),
                        point(0.163, 0.08),
                        point(0.067, 0.93),
                        point(-0.221, 1.17),
                        point(-0.125, -0.88),
                    ],
                    level,
                    level + 0.061,
                    paint,
                );
                self.prism(
                    [
                        point(0.126, -0.79),
                        point(0.139, 0.01),
                        point(0.062, 0.847),
                        point(-0.196, 1.091),
                        point(-0.12, -0.846),
                    ],
                    level - 0.019,
                    level,
                    GUNMETAL,
                );
            }
            self.insignia(
                p + vec3(-0.014, 0.104, 0.),
                Quat::IDENTITY,
                0.195,
                0.164,
                true,
            );
            if heavy {
                for i in 0..3 {
                    let at = p + vec3(
                        0.105 - 0.032 * i as f32,
                        -0.085 + 0.072 * i as f32,
                        0.153 * side,
                    );
                    self.plate(
                        at,
                        vec3(0.066, 0.032, 0.034),
                        Quat::from_rotation_y(0.82 * side),
                        BONE,
                    );
                }
            }
        } else {
            let width = if heavy { 0.284 } else { 0.239 };
            self.armour(
                p - Vec3::Y * 0.024,
                vec3(0.314, 0.247, width - 0.012),
                Quat::IDENTITY,
                0.035,
                GUNMETAL,
            );
            self.armour(p, vec3(0.328, 0.218, width), Quat::IDENTITY, 0.036, paint);
            self.armour(
                p + Vec3::Y * 0.102,
                vec3(0.291, 0.043, width - 0.032),
                Quat::IDENTITY,
                0.024,
                paint,
            );
            self.insignia(p + Vec3::Y * 0.124, Quat::IDENTITY, 0.273, 0.139, false);
            if heavy {
                for x in [-0.072, 0., 0.072] {
                    self.plate(
                        p + vec3(x, 0., side * width * 0.5),
                        vec3(0.034, 0.151, 0.032),
                        Quat::from_rotation_x(-0.131 * side),
                        STEEL,
                    );
                }
            } else {
                let at = p + Vec3::Z * side * width * 0.5;
                self.plate(at, vec3(0.135, 0.097, 0.015), Quat::IDENTITY, GUNMETAL);
                for y in [-0.02, 0.02] {
                    self.plate(
                        at + vec3(0., y, side * 0.009),
                        vec3(0.095, 0.017, 0.01),
                        Quat::IDENTITY,
                        STEEL,
                    );
                }
            }
        }
    }
}
