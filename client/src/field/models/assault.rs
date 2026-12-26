//! Field versions of the Spur and Kite. Reuse the infantry stride and
//! faction paints. The pack intakes and offset blade read from overhead.
use super::*;

impl Hull {
    fn saw(&mut self, grip: Vec3, pitch: f32, paint: u32, light: u32) {
        let turn = Quat::from_rotation_z(pitch);
        let tip = grip + turn * Vec3::X * 0.54;
        self.plate(tip, vec3(1.05, 0.16, 0.12), turn, GUNMETAL);
        self.plate(
            tip + turn * Vec3::Y * 0.09,
            vec3(1.04, 0.045, 0.14),
            turn,
            paint,
        );
        self.plate(tip + Vec3::Z * 0.066, vec3(0.88, 0.022, 0.018), turn, light);
        self.plate(grip, vec3(0.14, 0.34, 0.16), turn, STEEL);
        for n in 1..=8 {
            self.plate(
                grip + turn * vec3(n as f32 * 0.12, -0.1, 0.),
                vec3(0.068, 0.08, 0.08),
                turn * Quat::from_rotation_z(0.33),
                STEEL,
            );
        }
    }

    pub(super) fn pack(&mut self, origin: Vec3, paint: u32, light: u32) {
        for s in [-1., 1.] {
            let center = origin + vec3(-0.41, 1.22, s * 0.39);
            let tilt = Quat::from_rotation_z(-0.27) * Quat::from_rotation_x(s * 0.24);
            for (y, r, h, c) in [
                (0., 0.193, 0.81, DARK),
                (0.21, 0.214, 0.33, paint),
                (0.29, 0.219, 0.053, BONE),
                (0.4, 0.21, 0.08, STEEL),
                (0.448, 0.167, 0.03, DARK),
                (0.466, 0.108, 0.024, light),
                (0.48, 0.063, 0.02, GUNMETAL),
                (-0.21, 0.2, 0.052, light),
                (-0.36, 0.196, 0.13, STEEL),
                (-0.44, 0.15, 0.047, light),
            ] {
                self.add(
                    Cylinder::new(r, h).mesh().resolution(10).build(),
                    Transform::from_translation(center + tilt * Vec3::Y * y).with_rotation(tilt),
                    c,
                );
            }
            self.plate(
                center + vec3(-0.21, 0.21, 0.),
                vec3(0.18, 0.5, 0.08),
                Quat::from_rotation_z(0.36),
                paint,
            );
        }
        self.saw(origin + vec3(0.36, 0.75, 0.43), 0.58, paint, light);
        self.panel(
            (origin + vec3(0.49, 0.88, -0.36)).into(),
            [0.44, 0.15, 0.15],
            GUNMETAL,
        );
    }

    pub(super) fn bike(&mut self, paint: u32, light: u32) {
        for x in [-1.03, 1.03] {
            for (r, w, c) in [
                (0.44, 0.39, DARK),
                (0.32, 0.42, STEEL),
                (0.276, 0.44, paint),
                (0.247, 0.46, GUNMETAL),
                (0.14, 0.5, STEEL),
            ] {
                self.add(
                    Cylinder::new(r, w).mesh().resolution(16).build(),
                    Transform::from_xyz(x, 0.44, 0.)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    c,
                );
            }
        }
        self.panel([0., 0.58, 0.], [1.43, 0.41, 0.55], GUNMETAL);
        self.panel([-0.34, 0.82, 0.], [0.84, 0.22, 0.48], DARK);
        self.plate(
            vec3(-0.94, 0.97, 0.),
            vec3(0.82, 0.2, 0.5),
            Quat::from_rotation_z(-0.14),
            paint,
        );
        self.plate(
            vec3(0.39, 0.92, 0.),
            vec3(0.77, 0.32, 0.58),
            Quat::from_rotation_z(0.28),
            paint,
        );
        let rake = Quat::from_rotation_z(-0.36);
        for (x, y, w, h, d, c) in [
            (0.93, 1.07, 0.81, 0.21, 0.51, paint),
            (0.93, 1.21, 0.57, 0.11, 0.4, GLASS),
            (1.31, 0.974, 0.09, 0.08, 0.36, light),
        ] {
            self.plate(vec3(x, y, 0.), vec3(w, h, d), rake, c);
        }
        for s in [-1., 1.] {
            let z = s * 0.29;
            self.limb(
                vec3(-1.03, 0.44, z),
                vec3(-0.23, 0.53, z),
                0.12,
                0.12,
                STEEL,
            );
            self.limb(vec3(1.03, 0.44, z), vec3(0.68, 1.11, z), 0.12, 0.11, STEEL);
            self.panel([-0.87, 0.91, s * 0.34], [0.59, 0.3, 0.21], GUNMETAL);
            self.panel([-0.87, 1.08, s * 0.34], [0.6, 0.055, 0.23], STEEL);
            for x in [-1.01, -0.73] {
                self.add(
                    Cylinder::new(0.113, 0.081).mesh().resolution(8).build(),
                    Transform::from_xyz(x, 0.91, s * 0.45)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    0xdd4826,
                );
                self.panel([x, 0.91, s * 0.5], [0.101, 0.037, 0.025], BONE);
            }
            let knee = vec3(0.14, 0.8, s * 0.39);
            self.limb(vec3(-0.29, 0.98, z), knee, 0.24, 0.22, STEEL);
            self.limb(knee, vec3(-0.26, 0.51, s * 0.39), 0.22, 0.22, DARK);
            self.panel([0.18, 0.8, s * 0.39], [0.17, 0.2, 0.24], paint);
            self.panel([-0.04, 1.36, s * 0.38], [0.39, 0.32, 0.25], paint);
            self.panel([0.04, 1.53, s * 0.38], [0.09, 0.033, 0.23], BONE);
            self.limb(
                vec3(-0.04, 1.33, s * 0.39),
                vec3(0.38, 1.1, s * 0.49),
                0.19,
                0.19,
                GUNMETAL,
            );
        }
        self.plate(
            vec3(-0.1, 1.22, 0.),
            vec3(0.44, 0.62, 0.59),
            Quat::from_rotation_z(-0.57),
            paint,
        );
        self.collar(vec3(0.19, 1.65, 0.), 0.22, 0.35, BONE);
        self.panel([0.35, 1.62, 0.], [0.18, 0.22, 0.37], DARK);
        self.panel([0.45, 1.66, 0.], [0.036, 0.077, 0.34], light);
        self.saw(vec3(0.34, 1.06, 0.56), -0.21, paint, light);
    }
}
