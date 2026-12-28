//! Cockpits repeat the infantry helmet language at walker scale. The neck,
//! waist and shoulder axes are common so every weapon keeps its original aim.
use super::*;

impl Hull {
    pub(super) fn scout_cab(&mut self, paint: u32) {
        self.shell_sections(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                (2.081, -0.043, 1.132, 0.821, GUNMETAL),
                (2.277, 0.094, 1.719, 1.209, GUNMETAL),
                (2.473, 0.141, 1.912, 1.288, paint),
                (2.527, 0.139, 1.866, 1.277, STEEL),
                (2.629, 0.1, 1.834, 1.335, GLASS),
                (2.742, 0.1, 1.853, 1.357, MINT),
                (2.819, 0.105, 1.925, 1.386, DARK),
                (2.875, 0.105, 1.962, 1.401, paint),
            ],
        );
        self.dome(vec3(0.085, 2.727, 0.), vec3(5.59, 3.46, 4.43), paint);
        self.armour(
            vec3(1.021, 2.359, 0.),
            vec3(0.226, 0.36, 0.539),
            Quat::IDENTITY,
            0.048,
            GUNMETAL,
        );
        for z in [-0.144, 0., 0.144] {
            self.panel([1.143, 2.366, z], [0.028, 0.227, 0.061], DARK);
        }
        for side in SIDES {
            let shield = vec3(0.915, 2.365, side * 0.426);
            let turn = Quat::from_rotation_y(-side * 0.51);
            self.armour(shield, vec3(0.219, 0.326, 0.371), turn, 0.036, paint);
            self.plate(
                shield + turn * vec3(0.115, 0., -0.078 * side),
                vec3(0.027, 0.293, 0.095),
                turn,
                BONE,
            );
            self.walker_shoulder(side, paint);
            self.walker_stack(side, paint);
        }
    }

    pub(super) fn vanguard_cab(&mut self, paint: u32) {
        self.shell_sections(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                (2.064, 0., 1.042, 0.777, GUNMETAL),
                (2.348, 0.08, 1.604, 1.216, DARK),
                (2.546, 0.059, 1.827, 1.268, paint),
                (2.638, 0.084, 1.863, 1.285, DARK),
                (2.893, 0.132, 1.89, 1.31, GLASS),
                (3.005, 0.124, 1.936, 1.387, paint),
                (3.302, -0.089, 1.458, 1.239, paint),
                (3.481, -0.211, 0.763, 0.692, paint),
            ],
        );
        self.insignia(vec3(-0.186, 3.482, 0.), Quat::IDENTITY, 0.639, 0.586, true);
        for side in SIDES {
            // Both rails are visible over the shoulder leaves, including
            // when the fusion shutters rise behind them.
            let at = vec3(-0.084, 3.031, side * 0.56);
            let tilt = Quat::from_rotation_z(0.422) * Quat::from_rotation_x(0.176 * side);
            self.shell_sections(
                at,
                tilt,
                &[
                    (-0.277, 0., 0.729, 0.323, GUNMETAL),
                    (0.161, 0., 0.81, 0.322, paint),
                    (0.839, -0.146, 0.392, 0.225, paint),
                    (0.914, -0.161, 0.354, 0.201, BONE),
                    (1.089, -0.204, 0.245, 0.144, paint),
                ],
            );
            // The chevron is built into the shield and repeats in the
            // glass slit immediately above it.
            let turn = Quat::from_rotation_y(-side * 0.453) * Quat::from_rotation_x(-side * 0.34);
            let cheek = vec3(0.928, 2.409, 0.333 * side);
            self.armour(cheek, vec3(0.291, 0.415, 0.869), turn, 0.063, paint);
            self.plate(
                cheek + turn * vec3(0.15, -0.024, 0.),
                vec3(0.022, 0.092, 0.786),
                turn,
                BONE,
            );
            let sight = vec3(1.038, 2.77, 0.311 * side);
            self.armour(sight, vec3(0.132, 0.21, 0.784), turn, 0.024, DARK);
            self.plate(
                sight + turn * Vec3::X * 0.067,
                vec3(0.056, 0.111, 0.739),
                turn,
                GOLD,
            );
            self.plate(
                sight + turn * vec3(0.072, 0.135, 0.),
                vec3(0.104, 0.071, 0.785),
                turn,
                BONE,
            );
            for i in 0..3 {
                let n = i as f32;
                let y = 2.488 + 0.236 * n;
                let x = -0.188 + n * 0.097;
                let pt = |u: f32, z: f32| [x + u, side * (1.236 + z)];
                let deck = [
                    pt(0.76, -0.405),
                    pt(0.776, 0.137),
                    pt(0.316, 0.558),
                    pt(-0.943, 0.723),
                    pt(-0.606, -0.46),
                ];
                self.prism(deck, y - 0.061, y, GUNMETAL);
                self.prism(deck, y, y + 0.164, paint);
            }
            self.insignia(
                vec3(-0.024, 3.125, 1.304 * side),
                Quat::IDENTITY,
                0.958,
                0.83,
                true,
            );
            let back = vec3(-0.853, 2.706, 0.387 * side);
            self.armour(back, vec3(0.49, 0.891, 0.435), tilt, 0.06, GUNMETAL);
            for y in [-0.205, 0., 0.205] {
                self.plate(
                    back + tilt * vec3(-0.255, y, 0.),
                    vec3(0.073, 0.103, 0.369),
                    tilt,
                    STEEL,
                );
            }
        }
    }

    pub(super) fn gun_hood(&mut self, hub: Vec3, half_height: f32, paint: u32) {
        let deck = [
            [-0.602, -0.395],
            [0.714, -0.413],
            [1.359, -0.217],
            [1.359, 0.217],
            [0.714, 0.413],
            [-0.602, 0.395],
        ]
        .map(|[x, z]| [hub.x + x, hub.z + z]);
        let top = hub.y + half_height;
        self.prism(deck, top - 0.045, top + 0.071, paint);
        self.prism(
            deck,
            hub.y - half_height - 0.062,
            hub.y - half_height + 0.02,
            GUNMETAL,
        );
        self.insignia(
            vec3(hub.x + 0.61, top + 0.072, hub.z),
            Quat::IDENTITY,
            0.726,
            0.608,
            true,
        );
        for side in SIDES {
            let face = hub + vec3(0.525, 0.042, 0.394 * side);
            let pitch = Quat::from_rotation_z(-0.244);
            self.armour(face, vec3(0.754, 0.38, 0.111), pitch, 0.027, paint);
            self.plate(
                face + Vec3::Z * 0.059 * side,
                vec3(0.554, 0.071, 0.022),
                pitch,
                GOLD,
            );
        }
    }
}
