//! Mounts, carriages and tubes use the same local axes as Drive::attachments.
use super::*;
mod variants;

pub(super) fn artillery(kind: Kind, mut hull: Hull, paint: u32, light: u32) -> Parts {
    if kind == Kind::TrackedAA {
        hull.carrier(paint, light);
    }
    mounted_gun(kind, hull, paint, light)
}

fn mounted_gun(kind: Kind, mut hull: Hull, paint: u32, light: u32) -> Parts {
    let mut mount = Hull::default();
    let mut barrel = Hull::default();
    if kind == Kind::Battery {
        hull.titan(paint, light);
        mount.launcher(paint, light);
    } else {
        let base = if kind == Kind::TrackedAA {
            // A fixed bearing sleeve rises through the hatch deck. The
            // chamfered flange stays below the traversing gun assembly.
            hull.collar(Vec3::Y * 1.584, 0.428, 0.315, DARK);
            hull.collar(Vec3::Y * 1.49, 0.503, 0.143, GUNMETAL);
            hull.collar(Vec3::Y * 1.687, 0.545, 0.102, paint);
            1.82
        } else {
            hull.carriage(paint);
            for side in [-1., 1.] {
                hull.trail(paint, side);
            }
            0.8
        };
        hull.collar(vec3(0., base, 0.), 0.635, 0.21, GUNMETAL);
        mount.collar(vec3(0., base + 0.162, 0.), 0.543, 0.142, STEEL);
        mount.armour(
            vec3(-0.065, base + 0.413, 0.),
            vec3(1.09, 0.382, 1.04),
            Quat::IDENTITY,
            0.084,
            paint,
        );
        if kind == Kind::FieldGun {
            mount.shield(paint, light);
            barrel.cannon(vec3(3.06, 2.01, 0.), 0.2, true);
        } else {
            mount.autocannon(base, paint, light);
            for z in [-0.34, 0.34] {
                barrel.cannon(vec3(1.45, base + 1.37, z), 0.6, false);
            }
        }
    }
    Parts {
        body: hull.0.unwrap(),
        mount: mount.0,
        barrel: barrel.0,
    }
}

impl Hull {
    fn carriage(&mut self, paint: u32) {
        self.armour(
            vec3(0., 0.538, 0.),
            vec3(1.66, 0.378, 1.34),
            Quat::IDENTITY,
            0.08,
            paint,
        );
        self.panel([0.742, 0.53, 0.], [0.25, 0.22, 0.85], GUNMETAL);
        self.panel([0., 0.46, 0.], [0.32, 0.23, 1.82], STEEL);
        for side in [-1., 1.] {
            self.road_wheel(0., 0.994 * side, 0.46, paint);
            self.panel([0., 0.952, 0.835 * side], [0.69, 0.085, 0.467], GUNMETAL);
            for x in [-0.295, 0.295] {
                self.panel([x, 0.995, 0.835 * side], [0.09, 0.037, 0.43], BONE);
            }
        }
    }

    fn trail(&mut self, paint: u32, side: f32) {
        let heel = vec3(-1.996, 0.134, 0.846 * side);
        let pivot = vec3(-0.51, 0.536, 0.436 * side);
        // The slider starts inside its sleeve, avoiding coincident end faces.
        self.limb(pivot.lerp(heel, 0.44), heel, 0.182, 0.165, GUNMETAL);
        let centre = pivot.lerp(heel, 0.56);
        self.limb(centre, pivot.lerp(heel, 0.61), 0.269, 0.265, STEEL);
        self.limb(
            pivot.lerp(heel, 0.18) + Vec3::Y * 0.13,
            pivot.lerp(heel, 0.49) + Vec3::Y * 0.13,
            0.061,
            0.061,
            STEEL,
        );
        self.limb(pivot, pivot.lerp(heel, 0.63), 0.226, 0.223, paint);
        self.collar(pivot, 0.124, 0.319, STEEL);
        self.panel(heel.into(), [0.426, 0.268, 0.384], STEEL);
        self.collar(heel + Vec3::Y * 0.164, 0.116, 0.103, DARK);
        self.collar(heel + Vec3::Y * 0.242, 0.089, 0.071, STEEL);
        for offset in [-0.145, 0., 0.145] {
            self.panel(
                (heel + vec3(-0.214, -0.041, offset)).into(),
                [0.094, 0.183, 0.082],
                GUNMETAL,
            );
        }
        self.panel((heel + Vec3::X * -0.135).into(), [0.143, 0.12, 0.452], DARK);
    }

    fn shield(&mut self, paint: u32, light: u32) {
        self.armour(
            vec3(-0.18, 1.365, 0.),
            vec3(1.31, 0.557, 0.568),
            Quat::IDENTITY,
            0.085,
            GUNMETAL,
        );
        self.panel([-0.83, 1.39, 0.], [0.158, 0.325, 0.412], STEEL);
        for side in [-1., 1.] {
            self.handrail(
                vec3(-0.351, 1.502, 0.279 * side),
                Quat::from_rotation_x(side * FRAC_PI_2),
                0.278,
                STEEL,
            );
            self.panel([-0.411, 1.287, 0.277 * side], [0.627, 0.191, 0.091], DARK);
            for dx in [-0.18, -0.06, 0.06, 0.18] {
                self.panel(
                    [-0.411 + dx, 1.29, 0.319 * side],
                    [0.061, 0.143, 0.034],
                    STEEL,
                );
            }
            // A deep cut beside the breech preserves the line of fire even
            // with the carriage folded for towing.
            if light == GOLD {
                let at = |x, y, z: f32| vec3(x, y, side * z);
                let sweep = Quat::from_rotation_y(-0.53 * side);
                self.prism(
                    [
                        [0.667, side * 0.339],
                        [0.662, side * 0.571],
                        [0.11, side * 1.218],
                        [-0.123, side * 1.187],
                        [0.409, side * 0.339],
                    ],
                    1.134,
                    1.745,
                    paint,
                );
                self.prism(
                    [
                        [0.673, side * 0.35],
                        [0.623, side * 0.65],
                        [0.046, side * 1.356],
                        [-0.218, side * 1.422],
                        [0.296, side * 0.353],
                    ],
                    1.691,
                    1.887,
                    GUNMETAL,
                );
                self.prism(
                    [
                        [0.728, side * 0.371],
                        [0.581, side * 0.741],
                        [-0.187, side * 1.483],
                        [-0.163, side * 1.135],
                        [0.339, side * 0.362],
                    ],
                    1.871,
                    1.972,
                    paint,
                );
                self.plate(
                    at(0.302, 1.977, 0.711),
                    vec3(0.086, 0.018, 0.682),
                    sweep,
                    BONE,
                );
                self.plate(
                    at(0.414, 1.784, 0.967),
                    vec3(0.041, 0.083, 0.567),
                    Quat::from_rotation_y(-0.68 * side),
                    GOLD,
                );
                self.limb(
                    at(-0.301, 1.14, 0.294),
                    at(0.267, 1.454, 0.671),
                    0.126,
                    0.149,
                    STEEL,
                );
                continue;
            }
            let rake = Quat::from_rotation_y(0.18 * side) * Quat::from_rotation_z(0.21);
            let centre = vec3(0.365, 1.521, 0.674 * side);
            self.plate(centre, vec3(0.184, 0.923, 0.912), rake, paint);
            for (offset, size, color) in [
                ([0.107, -0.07, 0.], [0.085, 0.475, 0.76], GUNMETAL),
                ([0.157, -0.075, 0.], [0.053, 0.387, 0.658], paint),
                ([0.181, -0.075, 0.088], [0.043, 0.362, 0.094], BONE),
                ([0.181, -0.075, -0.088], [0.043, 0.362, 0.094], BONE),
                ([0.093, 0.311, -0.15 * side], [0.069, 0.097, 0.409], DARK),
                ([0.135, 0.311, -0.15 * side], [0.032, 0.047, 0.34], light),
            ] {
                self.plate(centre + rake * Vec3::from(offset), size.into(), rake, color);
            }
            for dx in [-0.212, 0.061] {
                for dz in [-0.267, 0.267] {
                    self.plate(
                        centre + rake * vec3(0.188, dx, dz),
                        Vec3::splat(0.043),
                        rake,
                        STEEL,
                    );
                }
            }
            self.plate(
                centre + rake * vec3(-0.119, -0.022, 0.),
                vec3(0.079, 0.702, 0.617),
                rake,
                GUNMETAL,
            );
            for y in [-0.26, 0.207] {
                self.plate(
                    centre + rake * vec3(-0.166, y, 0.),
                    vec3(0.046, 0.065, 0.644),
                    rake,
                    STEEL,
                );
            }
            self.limb(vec3(-0.44, 1.09, 0.31 * side), centre, 0.11, 0.11, STEEL);
        }
    }

    fn autocannon(&mut self, base: f32, paint: u32, light: u32) {
        self.armour(
            vec3(-0.245, base + 0.648, 0.),
            vec3(0.78, 0.34, 0.89),
            Quat::IDENTITY,
            0.074,
            GUNMETAL,
        );
        let eye = vec3(-0.263, base + 0.893, 0.);
        self.collar(eye - Vec3::Y * 0.087, 0.219, 0.15, DARK);
        self.armour(eye, vec3(0.452, 0.23, 0.47), Quat::IDENTITY, 0.035, paint);
        self.panel((eye + Vec3::X * 0.223).into(), [0.054, 0.117, 0.36], GLASS);
        self.panel((eye + Vec3::X * 0.257).into(), [0.023, 0.049, 0.29], light);
        for side in [-1., 1.] {
            self.panel(
                [-0.526, base + 0.594, 0.443 * side],
                [0.31, 0.33, 0.139],
                GUNMETAL,
            );
            self.handrail(
                vec3(-0.497, base + 0.764, 0.466 * side),
                Quat::from_rotation_x(side * FRAC_PI_2),
                0.187,
                STEEL,
            );
            let drum = vec3(-0.027, base + 0.546, 0.);
            for (z, r, w, color) in [
                (0.535, 0.311, 0.183, DARK),
                (0.662, 0.275, 0.19, paint),
                (0.76, 0.182, 0.047, STEEL),
                (0.786, 0.116, 0.042, GUNMETAL),
            ] {
                self.add(
                    Cylinder::new(r, w).mesh().resolution(12).build(),
                    Transform::from_translation(drum + Vec3::Z * (z * side))
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    color,
                );
            }
            for i in 0..6 {
                let turn = Quat::from_rotation_z(i as f32 * std::f32::consts::TAU / 6.);
                self.plate(
                    drum + turn * vec3(0., 0.204, 0.764 * side),
                    vec3(0.051, 0.054, 0.051),
                    turn,
                    STEEL,
                );
            }
            let tilt = Quat::from_rotation_z(0.6);
            let cradle = vec3(0.343, base + 0.61, 0.34 * side);
            self.plate(cradle, vec3(0.756, 0.336, 0.343), tilt, GUNMETAL);
            for dx in [-0.082, 0.047, 0.176] {
                self.plate(
                    cradle + tilt * vec3(dx, 0.014, 0.181 * side),
                    vec3(0.066, 0.218, 0.051),
                    tilt,
                    STEEL,
                );
            }
            self.plate(
                cradle + tilt * Vec3::Y * 0.169,
                vec3(0.463, 0.061, 0.298),
                tilt,
                paint,
            );
        }
    }

    // Walk from breech to muzzle, turn in over the lip, then return down
    // the bore. The recessed dark cap never passes the flash during recoil.
    fn cannon(&mut self, tip: Vec3, pitch: f32, heavy: bool) {
        let aim = Quat::from_rotation_z(pitch);
        let length = if heavy { 3.02 } else { 1.873 };
        let radius = if heavy { 0.119 } else { 0.084 };
        let ring = |u: f32, r: f32| -> [Vec3; 12] {
            std::array::from_fn(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
                tip + aim * vec3(-u * length, c * radius * r, s * radius * r)
            })
        };
        let mut a = ring(1., 1.54);
        self.facets((1..11).map(|i| [a[0], a[i + 1], a[i]]), GUNMETAL);
        for (u, r, color) in [
            (0.846, 1.54, GUNMETAL),
            (0.84, 1.67, STEEL),
            (0.819, 1.67, STEEL),
            (0.811, 1.54, DARK),
            (0.664, 1.54, GUNMETAL),
            (0.632, 1.54, STEEL),
            (0.605, 1.27, STEEL),
            (0.566, 1.27, DARK),
            (0.545, 1., STEEL),
            (0.247, 0.87, STEEL),
            (0.216, 0.87, DARK),
            (0.148, 0.87, STEEL),
            (0.134, 1.31, DARK),
            (0.046, 1.31, GUNMETAL),
            (0.046, 1.4, STEEL),
            (0., 1.4, STEEL),
            (0., 0.713, GUNMETAL),
            (0.112, 0.713, DARK),
        ] {
            let b = ring(u, r);
            self.ring_band(&a, &b, color);
            a = b;
        }
        self.facets((1..11).map(|i| [a[0], a[i], a[i + 1]]), 0x070b10);
    }

    fn launcher(&mut self, paint: u32, light: u32) {
        self.collar(vec3(0., 1.956, 0.), 0.759, 0.293, GUNMETAL);
        for side in [-1., 1.] {
            self.rocket_bank(paint, light, side);
        }
    }
    fn rocket_bank(&mut self, paint: u32, _light: u32, side: f32) {
        let pitch = Quat::from_rotation_z(0.204);
        let pod = vec3(0.028, 2.45, 0.612 * side);
        let mut plate = |pos: Vec3, size: Vec3, color| {
            self.plate(pod + pitch * pos, size, pitch, color);
        };
        plate(Vec3::ZERO, vec3(2.714, 0.847, 1.031), GUNMETAL);
        plate(vec3(0., 0.345, 0.), vec3(2.46, 0.285, 1.078), paint);
        plate(vec3(1.367, 0., 0.), vec3(0.064, 0.807, 0.964), DARK);
        plate(vec3(-1.36, 0., 0.), vec3(0.11, 0.717, 0.923), STEEL);
        for y in [-0.2, 0., 0.2] {
            plate(vec3(-1.42, y, 0.), vec3(0.051, 0.12, 0.756), DARK);
        }
        for x in [-0.87, 0.816] {
            plate(vec3(x, 0.04, 0.), vec3(0.126, 0.955, 1.123), STEEL);
            plate(vec3(x, 0.523, 0.), vec3(0.143, 0.043, 0.815), BONE);
        }
        for x in [-0.51, -0.29, -0.07, 0.15] {
            plate(vec3(x, 0.49, 0.), vec3(0.101, 0.03, 0.58), GUNMETAL);
        }
        // Side access door, two latch dogs and a removable service grip.
        plate(
            vec3(-0.03, -0.067, 0.522 * side),
            vec3(1.372, 0.481, 0.061),
            DARK,
        );
        plate(
            vec3(-0.03, -0.067, 0.553 * side),
            vec3(1.305, 0.408, 0.056),
            paint,
        );
        for x in [-0.51, 0.46] {
            plate(
                vec3(x, -0.26, 0.583 * side),
                vec3(0.167, 0.082, 0.042),
                STEEL,
            );
        }
        self.insignia(
            pod + pitch * vec3(0.492, 0.489, 0.),
            pitch,
            0.47,
            0.629,
            false,
        );
        self.handrail(
            pod + pitch * vec3(-0.498, 0.106, 0.578 * side),
            pitch * Quat::from_rotation_x(FRAC_PI_2 * side),
            0.231,
            STEEL,
        );
        self.stencil(
            pod + pitch * vec3(0.24, -0.067, 0.589 * side),
            pitch * Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI }),
            0.224,
            68,
        );
        for y in [-0.172, 0.172] {
            for z in [-0.225, 0.225] {
                for (x, r, h, color) in [(1.41, 0.165, 0.115, STEEL), (1.467, 0.127, 0.04, DARK)] {
                    self.add(
                        Cylinder::new(r, h).mesh().resolution(8).build(),
                        Transform::from_translation(pod + pitch * vec3(x, y, z))
                            .with_rotation(pitch * Quat::from_rotation_z(-FRAC_PI_2)),
                        color,
                    );
                }
            }
        }
    }
}

impl Hull {
    pub(super) fn radar(&mut self, mount: &mut Hull, paint: u32, light: u32) {
        self.guard(paint);
        // Only the pedestal stays on the truck as the aerial sweeps.
        for (height, radius, depth, color) in [
            (1.63, 0.44, 0.25, GUNMETAL),
            (1.773, 0.353, 0.143, paint),
            (2.07, 0.182, 0.56, STEEL),
            (2.303, 0.251, 0.113, DARK),
        ] {
            self.collar(vec3(-0.4, height, 0.), radius, depth, color);
        }
        let hub = vec3(-0.4, 2.389, 0.);
        mount.collar(hub, 0.282, 0.16, paint);
        let tilt = Quat::from_rotation_z(0.28);
        let centre = vec3(-0.4, 2.968, 0.);
        let at = |x, y, z| centre + tilt * vec3(x, y, z);
        mount.armour(
            centre,
            vec3(1.306, 0.239, 3.46),
            tilt * Quat::from_rotation_z(-FRAC_PI_2),
            0.054,
            paint,
        );
        mount.plate(at(0.12, 0., 0.), vec3(0.067, 1.083, 3.098), tilt, DARK);
        for i in -3..=3 {
            for row in [-1., 1.] {
                let z = i as f32 * 0.426;
                mount.plate(
                    at(0.162, 0.253 * row, z),
                    vec3(0.061, 0.459, 0.381),
                    tilt,
                    if i == 0 { light } else { GLASS },
                );
            }
        }
        for s in [-1., 1.] {
            mount.plate(
                at(-0.169, 0., 1.074 * s),
                vec3(0.164, 1.077, 0.157),
                tilt,
                GUNMETAL,
            );
            mount.plate(at(0., 0., 1.61 * s), vec3(0.271, 0.55, 0.126), tilt, BONE);
            for row in [-1., 1.] {
                mount.plate(
                    at(0., 0.448 * row, 1.635 * s),
                    vec3(0.258, 0.128, 0.152),
                    tilt,
                    STEEL,
                );
                mount.plate(
                    at(-0.161, 0.405 * row, 0.949 * s),
                    vec3(0.065, 0.074, 1.231),
                    tilt,
                    DARK,
                );
                mount.limb(
                    at(-0.181, 0.412 * row, 1.498 * s),
                    at(-0.187, 0., 1.074 * s),
                    0.066,
                    0.066,
                    STEEL,
                );
            }
            mount.plate(
                at(-0.183, 0., 0.691 * s),
                vec3(0.127, 0.556, 0.337),
                tilt,
                DARK,
            );
            for i in -2..=2 {
                mount.plate(
                    at(-0.257, 0.099 * i as f32, 0.691 * s),
                    vec3(0.058, 0.036, 0.283),
                    tilt,
                    STEEL,
                );
            }
            mount.limb(hub, at(-0.223, 0.231, 1.067 * s), 0.107, 0.116, STEEL);
            mount.plate(
                at(-0.173, 0., 0.39 * s),
                vec3(0.156, 0.812, 0.197),
                tilt,
                STEEL,
            );
        }
        mount.plate(
            at(-0.237, -0.114, 0.),
            vec3(0.361, 0.538, 0.856),
            tilt,
            GUNMETAL,
        );
    }

    pub(super) fn array(&mut self, paint: u32, light: u32) {
        self.guard(paint);
        self.array_pedestal(paint, light);
        self.array_banks(paint, light);
    }

    pub(super) fn array_pedestal(&mut self, paint: u32, light: u32) {
        let pivot = vec3(-0.456, 1.757, 0.);
        self.collar(pivot, 0.747, 0.369, GUNMETAL);
        self.collar(pivot + Vec3::Y * 0.29, 0.423, 0.281, STEEL);
        self.collar(pivot + Vec3::Y * 0.735, 0.209, 0.733, DARK);
        self.armour(
            pivot + Vec3::Y * 1.147,
            vec3(0.72, 0.302, 0.674),
            Quat::IDENTITY,
            0.074,
            paint,
        );
        self.panel([-0.12, 2.893, 0.], [0.092, 0.144, 0.441], GLASS);
        self.panel([-0.064, 2.893, 0.], [0.027, 0.059, 0.335], light);
    }

    pub(super) fn array_banks(&mut self, paint: u32, light: u32) {
        let pivot = vec3(-0.456, 1.757, 0.);
        // Splayed twin banks meet the pedestal on independent trunnions.
        for side in [-1., 1.] {
            let pod = vec3(-0.362, 2.373, 1.004 * side);
            let bank = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.41 * side);
            self.limb(pivot + Vec3::Y * 0.32, pod, 0.297, 0.277, STEEL);
            self.plate(pod, vec3(1.644, 0.485, 1.06), bank, GUNMETAL);
            let door = pod + bank * vec3(0., -0.055, 0.531 * side);
            self.plate(door, vec3(1.055, 0.31, 0.045), bank, DARK);
            for i in -2..=2 {
                self.plate(
                    door + bank * vec3(0.174 * i as f32, 0., 0.039 * side),
                    vec3(0.089, 0.22, 0.047),
                    bank,
                    STEEL,
                );
            }
            for end in [-1., 1.] {
                self.plate(
                    pod + bank * vec3(0.695 * end, 0., 0.568 * side),
                    vec3(0.081, 0.127, 0.049),
                    bank,
                    0xd6904e,
                );
            }
            for z in [-0.337, 0., 0.337] {
                let centre = pod + bank * vec3(0., 0.11, z);
                self.plate(centre, vec3(2.163, 0.378, 0.322), bank, paint);
                self.plate(
                    centre + bank * vec3(0.02, 0.19, 0.),
                    vec3(1.725, 0.026, 0.124),
                    bank,
                    DARK,
                );
                for (x, radius, width, color) in [
                    (-1.087, 0.145, 0.17, STEEL),
                    (-1.18, 0.106, 0.052, DARK),
                    (1.103, 0.156, 0.148, DARK),
                    (1.183, 0.108, 0.047, STEEL),
                    (1.217, 0.066, 0.058, light),
                ] {
                    self.add(
                        Cylinder::new(radius, width).mesh().resolution(8).build(),
                        Transform::from_translation(centre + bank * Vec3::X * x)
                            .with_rotation(bank * Quat::from_rotation_z(-FRAC_PI_2)),
                        color,
                    );
                }
            }
            for x in [-0.713, 0.695] {
                self.plate(
                    pod + bank * vec3(x, 0.043, 0.),
                    vec3(0.127, 0.602, 1.119),
                    bank,
                    STEEL,
                );
                self.plate(
                    pod + bank * vec3(x, 0.353, 0.),
                    vec3(0.13, 0.037, 0.837),
                    bank,
                    BONE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firing_ends_have_open_bores_aligned_with_the_recoil_axis() {
        for (kind, tip, pitch, offset) in [
            (Kind::FieldGun, vec3(3.06, 2.01, 0.), 0.2, 0.),
            (Kind::Towed, vec3(1.45, 2.17, 0.), 0.6, 0.34),
            (Kind::TrackedAA, vec3(1.45, 3.19, 0.), 0.6, 0.34),
        ] {
            let gun = parts(0, kind, None).barrel.unwrap();
            for z in [-offset, offset] {
                let local = |p: Vec3| Quat::from_rotation_z(-pitch) * (p - tip - Vec3::Z * z);
                let mut rim = 0;
                for face in gun.triangles().unwrap() {
                    let [a, b, c] = face.vertices.map(local);
                    assert!(a.x < 0.001, "{kind:?} extends past the flash");
                    if [a, b, c].iter().all(|p| p.x.abs() < 0.001) {
                        rim += 1;
                        assert!(
                            (a + b + c).yz().length() / 3. > 0.04,
                            "{kind:?} capped muzzle"
                        );
                    }
                }
                assert!(rim >= 16, "{kind:?} is missing a muzzle ring");
            }
        }
    }

    #[test]
    fn towed_trails_rest_on_both_spades() {
        for kind in [Kind::Towed, Kind::FieldGun] {
            let body = parts(0, kind, None).body;
            for side in [-1., 1.] {
                assert!(
                    body.triangles().unwrap().any(|f| f
                        .vertices
                        .iter()
                        .all(|p| p.x < -1.6 && p.z * side > 0.4 && p.y.abs() < 0.001)),
                    "{kind:?}"
                );
            }
        }
    }

    #[test]
    fn outer_mounts_clear_fixed_armour_through_traverse() {
        for (kind, radius) in [
            (Kind::Battery, 1.1),
            (Kind::Towed, 0.625),
            (Kind::FieldGun, 0.625),
            (Kind::Radar, 0.45),
        ] {
            let rig = parts(0, kind, None);
            let axis = if kind == Kind::Radar { -0.4 } else { 0. };
            let outer = |mesh: &Mesh| {
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap()
                    .iter()
                    .filter(|[x, _, z]| (x - axis).hypot(*z) > radius)
                    .map(|p| p[1])
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
                        (lo.min(y), hi.max(y))
                    })
            };
            let (_, roof) = outer(&rig.body);
            let (floor, _) = outer(rig.mount.as_ref().unwrap());
            assert!(
                floor > roof,
                "{kind:?} at {floor} intersects deck at {roof}"
            );
        }
    }

    #[test]
    fn radar_has_a_braced_backplane_and_array_has_outboard_launch_tubes() {
        let mast = parts(0, Kind::Radar, None).mount.unwrap();
        let array = model(0, Kind::Array);
        for side in [-1., 1.] {
            assert!(
                mast.triangles()
                    .unwrap()
                    .any(|f| f.vertices.iter().all(|p| p.x < -0.67 && p.z * side > 0.8))
            );
            assert!(array.triangles().unwrap().any(|f| {
                f.vertices
                    .iter()
                    .all(|p| p.x > 0.62 && p.y > 2.1 && p.z * side > 0.8)
            }));
        }
    }
}

#[test]
fn battery_and_towed_guns_offer_clear_grips_on_both_sides() {
    for kind in [Kind::Towed, Kind::TrackedAA, Kind::Battery, Kind::FieldGun] {
        let mount = parts(0, kind, None).mount.unwrap();
        let (x, y, z) = match kind {
            Kind::Battery => (-0.551, 2.448, 1.19),
            Kind::FieldGun => (-0.351, 1.502, 0.34),
            _ => (
                -0.39,
                if kind == Kind::TrackedAA {
                    2.584
                } else {
                    1.564
                },
                0.51,
            ),
        };
        for side in [-1., 1.] {
            assert!(
                mount
                    .triangles()
                    .unwrap()
                    .any(|f| f.vertices.iter().all(|p| (p.x - x).abs() < 0.202
                        && (p.y - y).abs() < 0.059
                        && p.z * side > z)),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn tracked_mount_has_a_continuous_support_between_deck_and_bearing() {
    let body = parts(0, Kind::TrackedAA, None).body;
    for y in [1.46, 1.54, 1.63, 1.716] {
        assert!(
            body.triangles().unwrap().any(|tri| {
                let p = tri.vertices;
                p.iter().all(|v| v.xz().length() < 0.457)
                    && p.iter().any(|v| v.y < y)
                    && p.iter().any(|v| v.y > y)
            }),
            "gap at {y}"
        );
    }
}

pub(super) fn refit(u: &UnitType, kind: Kind, paint: u32, light: u32) -> Outfit {
    if kind == Kind::Battery {
        if u.id == "sdf_orbital_lance_strike" {
            return uplink(paint, light);
        }
        return battery(u, paint, light);
    }
    let mut hull = Hull::default();
    tracks::housings(&mut hull, kind);
    let vanguard = u.id.starts_with("vanguard_");
    if kind == Kind::TrackedAA {
        motor::gun_carrier(&mut hull, kind, paint, vanguard);
    }
    let mut parts = mounted_gun(kind, hull, paint, light);
    parts.barrel = None;
    let tracked = kind == Kind::TrackedAA;
    if !tracked {
        let mut chassis = Hull::default();
        chassis.carriage(paint);
        if kind == Kind::Towed {
            motor::gun_carrier(&mut chassis, kind, paint, vanguard);
        }
        parts.body = chassis.0.unwrap();
    }
    let mut out = Outfit::new(parts);
    variants::carriage(&mut out, u, tracked, paint, light);
    if !tracked {
        for side in [-1., 1.] {
            let mut leg = Hull::default();
            leg.trail(paint, side);
            out.add(
                leg.0.unwrap(),
                0,
                None,
                if side < 0. { trail::<-1> } else { trail::<1> },
            );
        }
        let mut console = Hull::default();
        console.armour(
            vec3(-0.65, 1.18, 0.48),
            vec3(0.283, 0.213, 0.425),
            Quat::IDENTITY,
            0.031,
            GUNMETAL,
        );
        console.panel([-0.802, 1.193, 0.48], [0.037, 0.114, 0.281], light);
        console.limb(
            vec3(-0.58, 1., 0.309),
            vec3(-0.62, 1.21, 0.483),
            0.087,
            0.087,
            STEEL,
        );
        console.armour(
            vec3(-0.96, 0.55, 0.57),
            vec3(0.881, 0.116, 0.614),
            Quat::IDENTITY,
            0.033,
            DARK,
        );
        console.limb(
            vec3(-0.34, 1.053, 0.32),
            vec3(-0.916, 0.554, 0.488),
            0.137,
            0.12,
            STEEL,
        );
        out.add(console.0.unwrap(), 0, None, ring);
        out.add(
            assault::gunner(paint, light),
            0,
            None,
            variants::operator(u),
        );
    }
    if kind == Kind::FieldGun {
        field_piece(&mut out, u, paint, light);
    } else {
        let base = if tracked { 1.82 } else { 0.8 };
        for side in [-1., 1.] {
            let mut gun = Hull::default();
            let tip = vec3(1.873, 0., side * 0.34);
            gun.cannon(tip, 0., false);
            if u.id.starts_with("vanguard") {
                for i in 0..4 {
                    gun.tube(
                        tip - Vec3::X * (0.621 + 0.102 * i as f32),
                        0.056,
                        0.137,
                        paint,
                    );
                }
                gun.tube(tip - Vec3::X * 0.506, 0.083, 0.116, light);
            }
            let pose: fn(&Action) -> Transform =
                match (tracked, side < 0., u.id.starts_with("vanguard")) {
                    (true, true, true) => aa::<true, 0, true>,
                    (true, true, false) => aa::<true, 0, false>,
                    (true, false, true) => aa::<true, 1, true>,
                    (true, false, false) => aa::<true, 1, false>,
                    (false, true, true) => aa::<false, 0, true>,
                    (false, true, false) => aa::<false, 0, false>,
                    (false, false, true) => aa::<false, 1, true>,
                    (false, false, false) => aa::<false, 1, false>,
                };
            out.add(gun.0.unwrap(), 0, Some(tip), pose);
        }
        let mut sight = Hull::default();
        sight.collar(vec3(-0.254, base + 0.827, 0.), 0.186, 0.291, DARK);
        sight.armour(
            vec3(-0.254, base + 1.044, 0.),
            vec3(0.381, 0.251, 0.61),
            Quat::IDENTITY,
            0.042,
            paint,
        );
        sight.panel([-0.048, base + 1.051, 0.], [0.042, 0.132, 0.51], GLASS);
        for z in [-0.182, 0.182] {
            sight.tube(vec3(-0.015, base + 1.051, z), 0.058, 0.063, light);
        }
        variants::sight(&mut out, sight, u, base, paint, light);
    }
    out
}

fn ring(a: &Action) -> Transform {
    Transform::from_rotation(Quat::from_rotation_y(-a.turret))
}
fn trail<const SIDE: i8>(a: &Action) -> Transform {
    let s = SIDE as f32;
    hinge(
        vec3(-0.51, 0.536, 0.436 * s),
        Quat::from_rotation_y(-0.293 * s * a.stow) * Quat::from_rotation_z(-0.15 * a.stow),
    )
}
fn aa<const TRACKED: bool, const BARREL: usize, const PULSE: bool>(a: &Action) -> Transform {
    let pitch = if a.aimed {
        a.pitch.clamp(0.093, 1.22)
    } else {
        if PULSE {
            0.741 + (1.43 * a.time).sin() * 0.123
        } else {
            0.546 + (0.81 * a.time).sin() * 0.091
        }
    };
    let y = if TRACKED { 2.133 } else { 1.113 };
    let recoil = if a.index == BARREL {
        if PULSE {
            0.166 * a.kick
        } else {
            0.219 * a.kick
        }
    } else {
        0.
    };
    ring(a)
        * Transform::from_xyz(-0.096, y, 0.)
            .with_rotation(Quat::from_rotation_z(pitch * (1. - a.stow)))
        * Transform::from_xyz(-recoil, 0., 0.)
}

fn tube_pose(a: &Action, elevation: f32, travel: f32, base: Vec3) -> Transform {
    tube_travel(a, elevation, travel, base, stroke)
}

fn slider(a: &Action, elevation: f32, travel: f32, base: Vec3) -> Transform {
    tube_travel(a, elevation, travel, base, slide_return)
}

fn tube_travel(
    a: &Action,
    elevation: f32,
    travel: f32,
    base: Vec3,
    curve: fn(f32, f32) -> f32,
) -> Transform {
    let recovery = 0.243 + travel * 1.472;
    let recoil = curve(a.age, recovery);
    let reload = ((a.age / recovery - 0.19) * 1.21).clamp(0., 1.);
    let lower = (reload * std::f32::consts::PI).sin().powi(2) * travel * 0.297;
    let pitch =
        (elevation + a.pitch.clamp(-0.086, 0.24) + recoil * travel * 0.157 - lower) * (1. - a.stow);
    ring(a)
        * Transform::from_translation(base).with_rotation(Quat::from_rotation_z(pitch))
        * Transform::from_xyz(-recoil * travel, 0., 0.)
}

fn field_piece(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    const P: Vec3 = Vec3::new(0.096, 1.41, 0.);
    let laser = u.id == "sdf_field_gun_heavy_lascannon";
    let ion = u.id == "vanguard_ion_battery";
    if laser || ion {
        for &z in if laser {
            &[-0.185, 0.185][..]
        } else {
            &[0.][..]
        } {
            let mut beam = Hull::default();
            let end = vec3(if laser { 2.671 } else { 3.064 }, 0., z);
            let r = if laser { 0.163 } else { 0.256 };
            beam.tube(end - Vec3::X * 1.619, 2.946, r * 0.79, DARK);
            for i in 0..7 {
                let p = end - Vec3::X * (0.648 + i as f32 * 0.18);
                beam.tube(p, 0.113, r * 1.17, if ion { STEEL } else { paint });
                beam.tube(p - Vec3::X * 0.09, 0.063, r, light);
            }
            if ion {
                for side in [-1., 1.] {
                    beam.armour(
                        end + vec3(-1.277, 0., side * 0.297),
                        vec3(1.541, 0.183, 0.128),
                        Quat::IDENTITY,
                        0.04,
                        paint,
                    );
                }
            }
            beam.tube(end - Vec3::X * 0.297, 0.416, r, GUNMETAL);
            beam.tube(end - Vec3::X * 0.296, 0.072, r * 1.08, BONE);
            beam.muzzle(end, r, STEEL, light);
            out.add(
                beam.0.unwrap(),
                0,
                Some(end),
                if ion {
                    |a| slider(a, 0.148, 0.137, P)
                } else if z < 0. {
                    variants::beam::<0>
                } else {
                    variants::beam::<1>
                },
            );
        }
    } else {
        let mut gun = Hull::default();
        let bombast = u.id == "sdf_field_gun_bombast";
        let end = Vec3::X * if bombast { 3.02 } else { 2.563 };
        gun.cannon(end, 0., true);
        if light == GOLD {
            for side in [-1., 1.] {
                gun.prism(
                    [
                        [1.957, side * 0.054],
                        [1.359, side * 0.231],
                        [0.791, side * 0.228],
                        [0.615, side * 0.086],
                    ],
                    -0.129,
                    0.133,
                    paint,
                );
            }
            gun.insignia(vec3(1.12, 0.141, 0.), Quat::IDENTITY, 0.32, 0.424, true);
        } else {
            for x in [0.887, 1.167, 1.447] {
                gun.tube(Vec3::X * x, 0.147, 0.19, paint);
                gun.tube(Vec3::X * (x + 0.069), 0.037, 0.203, STEEL);
            }
        }
        if bombast {
            gun.armour(
                end - Vec3::X * 0.316,
                vec3(0.325, 0.346, 0.638),
                Quat::IDENTITY,
                0.064,
                GUNMETAL,
            );
            for z in [-0.221, 0.221] {
                gun.panel(
                    (end + vec3(-0.32, 0.177, z)).into(),
                    [0.19, 0.022, 0.104],
                    DARK,
                );
            }
        } else {
            gun.tube(vec3(0.931, -0.198, 0.), 1.555, 0.096, paint);
            gun.tube(vec3(1.725, -0.198, 0.), 0.124, 0.108, DARK);
            if u.id.starts_with("vanguard") {
                for x in [1.04, 1.22, 1.4] {
                    gun.tube(Vec3::X * x, 0.086, 0.17, STEEL);
                }
                gun.tube(Vec3::X * 1.56, 0.124, 0.129, light);
            }
        }
        out.add(
            gun.0.unwrap(),
            0,
            Some(end),
            if bombast {
                |a| tube_pose(a, 0.196, 0.406, P)
            } else if u.id.starts_with("vanguard") {
                |a| slider(a, 0.39, 0.274, P)
            } else {
                |a| tube_pose(a, 0.312, 0.314, P)
            },
        );
    }
}

fn battery(u: &UnitType, paint: u32, light: u32) -> Outfit {
    let mut hull = Hull::default();
    tracks::housings(&mut hull, Kind::Battery);
    hull.titan(paint, light);
    tanks::deck(&mut hull, paint, u.id.starts_with("vanguard_"));
    hull.collar(Vec3::Y * 1.82, 0.885, 0.261, DARK);
    hull.collar(Vec3::Y * 1.956, 0.759, 0.293, GUNMETAL);
    let mut out = Outfit::new(Parts {
        body: hull.0.unwrap(),
        mount: None,
        barrel: None,
    });
    variants::outriggers(&mut out, u, paint, light);
    match u.id.as_str() {
        "sdf_barrage_launcher" => {
            tanks::bow(&mut out, paint, light);
            for side in [-1., 1.] {
                let mut bank = Hull::default();
                bank.rocket_bank(paint, light, side);
                out.add(bank.0.unwrap(), 0, None, variants::rack);
            }
            variants::rockets(&mut out, light);
        }
        "sdf_vortex_missile" => {
            let mut cradle = Hull::default();
            for side in [-1., 1.] {
                let z = 0.818 * side;
                cradle.armour(
                    vec3(0., 2.217, z),
                    vec3(0.887, 0.671, 0.203),
                    Quat::IDENTITY,
                    0.085,
                    paint,
                );
                cradle.limb(
                    vec3(0., 2.186, z),
                    vec3(-0.678, 1.953, 0.557 * side),
                    0.159,
                    0.179,
                    STEEL,
                );
                cradle.limb(
                    vec3(0., 2.186, z),
                    vec3(0.678, 1.953, 0.557 * side),
                    0.159,
                    0.179,
                    STEEL,
                );
            }
            out.add(cradle.0.unwrap(), 0, None, ring);
            let mut silo = Hull::default();
            let end = Vec3::X * 2.026;
            silo.tube(Vec3::ZERO, 3.521, 0.596, GUNMETAL);
            for x in [-1.59, -0.91, 0.61, 1.433] {
                silo.tube(Vec3::X * x, 0.201, 0.677, paint);
                silo.tube(Vec3::X * (x + 0.133), 0.053, 0.638, BONE);
            }
            for side in [-1., 1.] {
                let z = 0.638 * side;
                silo.armour(
                    vec3(0., 0., z),
                    vec3(3.093, 0.366, 0.226),
                    Quat::IDENTITY,
                    0.094,
                    paint,
                );
                silo.stencil(
                    vec3(-0.842, 0., side * 0.756),
                    Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI }),
                    0.245,
                    91,
                );
                silo.pin_rail(side, paint);
            }
            silo.panel([0., 0.611, 0.], [1.269, 0.124, 0.421], paint);
            silo.insignia(vec3(0., 0.674, 0.), Quat::IDENTITY, 1.081, 0.349, false);
            silo.tube(Vec3::X * 1.777, 0.159, 0.564, STEEL);
            silo.muzzle(end, 0.565, DARK, 0x080d15);
            out.add(silo.0.unwrap(), 0, Some(end), variants::rail);
            variants::warhead(&mut out, end, paint, light);
        }
        _ => {
            let pulse = u.id == "vanguard_thunderhead";
            let mut turret = Hull::default();
            turret.armour(
                vec3(-0.295, 2.186, 0.),
                vec3(2.465, 0.76, 1.922),
                Quat::IDENTITY,
                0.182,
                paint,
            );
            turret.armour(
                vec3(-0.879, 2.596, 0.),
                vec3(1.174, 0.19, 1.774),
                Quat::IDENTITY,
                0.072,
                GUNMETAL,
            );
            turret.panel([0.714, 2.365, 0.], [0.772, 0.739, 0.819], DARK);
            for side in [-1., 1.] {
                let z = side * 0.856;
                for x in [-1.267, -0.777, -0.287] {
                    turret.armour(
                        vec3(x, 2.231, z),
                        vec3(0.416, 0.44, 0.384),
                        Quat::IDENTITY,
                        0.041,
                        GUNMETAL,
                    );
                    turret.panel([x, 2.247, 1.054 * side], [0.193, 0.116, 0.034], paint);
                    turret.handrail(vec3(x, 2.479, z), Quat::IDENTITY, 0.212, STEEL);
                }
                turret.armour(
                    vec3(0.421, 2.344, side * 0.58),
                    vec3(0.919, 0.814, 0.48),
                    Quat::from_rotation_y(0.165 * side),
                    0.079,
                    paint,
                );
                turret.panel([0.906, 2.392, side * 0.5], [0.064, 0.119, 0.283], light);
            }
            if pulse {
                for s in [-1., 1.] {
                    turret.prism(
                        [
                            [1.092, s * 0.453],
                            [0.436, s * 0.996],
                            [-1.664, s * 1.209],
                            [-1.229, s * 0.591],
                        ],
                        2.29,
                        2.562,
                        paint,
                    );
                    turret.prism(
                        [
                            [0.876, s * 0.544],
                            [0.209, s * 0.99],
                            [-1.562, s * 1.218],
                            [-0.59, s * 0.696],
                        ],
                        2.558,
                        2.653,
                        GUNMETAL,
                    );
                    turret.prism(
                        [
                            [0.435, s * 0.734],
                            [-0.112, s * 0.961],
                            [-1.419, s * 1.171],
                            [-0.64, s * 0.918],
                        ],
                        2.654,
                        2.686,
                        GOLD,
                    );
                }
            }
            turret.insignia(vec3(0.678, 2.736, 0.), Quat::IDENTITY, 0.576, 0.651, pulse);
            turret.collar(vec3(-0.749, 2.693, -0.394), 0.333, 0.12, STEEL);
            turret.collar(vec3(-0.749, 2.76, -0.394), 0.268, 0.072, paint);
            turret.handrail(vec3(-0.749, 2.824, -0.394), Quat::IDENTITY, 0.304, DARK);
            out.add(turret.0.unwrap(), 0, None, ring);
            let mut gun = Hull::default();
            let end = Vec3::X * if pulse { 3.19 } else { 3.706 };
            gun.cannon(end, 0., true);
            gun.tube(Vec3::X * 0.708, 1.891, 0.218, STEEL);
            gun.tube(Vec3::X * 0.501, 0.946, 0.278, GUNMETAL);
            for z in [-0.205, 0.205] {
                gun.tube(vec3(0.971, 0.147, z), 1.644, 0.083, paint);
            }
            if pulse {
                for side in [-1., 1.] {
                    gun.prism(
                        [
                            [2.552, side * 0.124],
                            [1.63, side * 0.337],
                            [0.557, side * 0.361],
                            [0.523, side * 0.134],
                        ],
                        -0.164,
                        0.121,
                        paint,
                    );
                }
                for x in [1.441, 1.586, 1.731] {
                    gun.tube(Vec3::X * x, 0.063, 0.234, light);
                }
            } else {
                gun.armour(
                    end - Vec3::X * 0.421,
                    vec3(0.521, 0.379, 0.656),
                    Quat::IDENTITY,
                    0.081,
                    GUNMETAL,
                );
                for z in [-0.224, 0.224] {
                    for x in [0.297, 0.417, 0.537] {
                        gun.panel((end + vec3(-x, 0.19, z)).into(), [0.056, 0.014, 0.15], DARK);
                    }
                }
            }
            out.add(
                gun.0.unwrap(),
                0,
                Some(end),
                if pulse {
                    |a| slider(a, 0.361, 0.372, vec3(0.715, 2.377, 0.))
                } else {
                    |a| tube_pose(a, 0.295, 0.521, vec3(0.715, 2.377, 0.))
                },
            );
            if pulse {
                let mut head = Hull::default();
                let base = vec3(-0.749, 2.906, 0.394);
                head.collar(base - Vec3::Y * 0.132, 0.231, 0.29, STEEL);
                head.armour(
                    base,
                    vec3(0.581, 0.336, 0.516),
                    Quat::IDENTITY,
                    0.075,
                    paint,
                );
                head.tube(base + Vec3::X * 0.459, 0.551, 0.104, DARK);
                head.muzzle(base + Vec3::X * 0.799, 0.121, STEEL, light);
                out.add(head.0.unwrap(), 1, Some(base + Vec3::X * 0.799), |a| {
                    tanks::roof(a, vec3(-0.749, 2.906, 0.394))
                });
            } else {
                tanks::bow(&mut out, paint, light);
            }
        }
    }
    out
}

impl Hull {
    fn pin_rail(&mut self, side: f32, paint: u32) {
        let at = vec3(0., 0., side * 0.784);
        for (z, r, c) in [
            (0., 0.313, STEEL),
            (0.047, 0.24, DARK),
            (0.092, 0.145, paint),
        ] {
            self.add(
                Cylinder::new(r, 0.117).mesh().resolution(12).build(),
                Transform::from_translation(at + Vec3::Z * z * side)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                c,
            );
        }
    }
}

fn uplink(paint: u32, light: u32) -> Outfit {
    let mut pedestal = Hull::default();
    for i in 0..3 {
        let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 3.);
        let heel = turn * vec3(1.42, 0.12, 0.);
        pedestal.armour(heel, vec3(0.644, 0.24, 0.65), turn, 0.064, GUNMETAL);
        pedestal.collar(heel + Vec3::Y * 0.14, 0.179, 0.24, STEEL);
        pedestal.collar(heel + Vec3::Y * 0.294, 0.126, 0.098, DARK);
        for side in [-1., 1.] {
            let at = |x, y, z: f32| turn * vec3(x, y, z * side);
            pedestal.limb(
                at(1.427, 0.374, 0.063),
                at(0.706, 1.084, 0.183),
                0.068,
                0.068,
                STEEL,
            );
            pedestal.limb(
                at(1.114, 0.691, 0.115),
                at(0.691, 1.104, 0.183),
                0.119,
                0.113,
                GUNMETAL,
            );
            pedestal.plate(
                at(1.514, 0.237, 0.229),
                vec3(0.25, 0.032, 0.077),
                turn,
                BONE,
            );
            pedestal.collar(at(1.249, 0.247, 0.219), 0.052, 0.051, STEEL);
        }
        let panel = turn * Quat::from_rotation_z(0.341);
        pedestal.armour(
            turn * vec3(0.806, 0.874, 0.),
            vec3(0.206, 0.347, 0.412),
            panel,
            0.042,
            paint,
        );
        pedestal.plate(
            turn * vec3(0.915, 0.913, 0.),
            vec3(0.049, 0.236, 0.31),
            panel,
            GLASS,
        );
        for z in [-0.087, 0., 0.087] {
            pedestal.plate(
                turn * vec3(0.936, 0.923, z),
                vec3(0.021, 0.124, 0.042),
                panel,
                light,
            );
        }
        pedestal.limb(heel, turn * vec3(0.336, 1.16, 0.), 0.255, 0.358, paint);
        pedestal.limb(
            heel + Vec3::Y * 0.15,
            turn * vec3(0.436, 0.651, 0.),
            0.119,
            0.177,
            STEEL,
        );
    }
    for (y, r, h, tint) in [
        (0.743, 0.49, 0.781, DARK),
        (0.917, 0.592, 0.221, STEEL),
        (1.127, 0.739, 0.183, paint),
        (1.267, 0.511, 0.127, light),
        (1.377, 0.611, 0.196, DARK),
    ] {
        pedestal.collar(Vec3::Y * y, r, h, tint);
    }
    let mut out = Outfit::new(Parts {
        body: pedestal.0.unwrap(),
        mount: None,
        barrel: None,
    });
    let mut emitter = Hull::default();
    for (y, r, h, tint) in [
        (1.541, 0.774, 0.182, STEEL),
        (1.735, 0.604, 0.222, paint),
        (1.867, 0.564, 0.097, DARK),
        (1.935, 0.376, 0.064, light),
        (2.013, 0.19, 0.159, BONE),
    ] {
        emitter.collar(Vec3::Y * y, r, h, tint);
    }
    for i in 0..8 {
        let turn = Quat::IDENTITY;
        let mut petal = Hull::default();
        petal.armour(
            turn * vec3(0.875, 1.856, 0.),
            vec3(0.697, 0.174, 0.51),
            turn * Quat::from_rotation_z(0.603),
            0.045,
            paint,
        );
        petal.plate(
            turn * vec3(0.914, 2.011, 0.),
            vec3(0.416, 0.039, 0.331),
            turn * Quat::from_rotation_z(0.603),
            light,
        );
        petal.plate(
            turn * vec3(1.122, 2.063, 0.),
            vec3(0.094, 0.239, 0.539),
            turn * Quat::from_rotation_z(0.603),
            STEEL,
        );
        petal.panel([1.064, 2.166, 0.], [0.147, 0.109, 0.484], GUNMETAL);
        petal.insignia(vec3(1.064, 2.221, 0.), Quat::IDENTITY, 0.135, 0.389, false);
        petal.tube(vec3(0.818, 1.737, 0.), 0.361, 0.081, STEEL);
        out.add(petal.0.unwrap(), 0, None, variants::petal(i));
    }
    let mut reticle = Hull::default();
    for i in 0..4 {
        let turn = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
        reticle.limb(
            turn * vec3(0.411, 1.893, 0.),
            turn * vec3(0.336, 2.33, 0.),
            0.079,
            0.088,
            GUNMETAL,
        );
        reticle.armour(
            turn * vec3(0.291, 2.323, 0.),
            vec3(0.21, 0.127, 0.206),
            turn,
            0.027,
            STEEL,
        );
        reticle.plate(
            turn * vec3(0.281, 2.396, 0.),
            vec3(0.109, 0.031, 0.115),
            turn,
            light,
        );
    }
    reticle.collar(Vec3::Y * 2.089, 0.131, 0.117, GLASS);
    reticle.collar(Vec3::Y * 2.171, 0.096, 0.048, light);
    out.add(reticle.0.unwrap(), 0, Some(Vec3::Y * 2.199), |a| {
        Transform::from_xyz(0., 0.474 * stroke(a.age, 1.13), 0.)
            .with_rotation(Quat::from_rotation_y(-a.time * 1.19))
    });
    out.add(emitter.0.unwrap(), 0, None, |a| {
        Transform::from_xyz(0., 0.191 * stroke(a.age, 0.94), 0.)
            .with_rotation(Quat::from_rotation_y(a.time * 0.66 + 0.223 * a.kick))
    });
    out
}
