//! Tanks face +X. The turret turns about the hull origin and the gun
//! slides independently inside the mantlet.
use super::*;

impl Kind {
    pub(in super::super) fn tank_muzzle(self) -> Option<Vec3> {
        let (reach, height) = match self {
            Self::Titan | Self::BastionCommand => (2.775, 2.18),
            Self::BastionHunter => (3.28, 2.18),
            Self::BastionRotary => (2.43, 2.18),
            Self::BastionSiege => (1.85, 2.18),
            Self::Behemoth => (2.91, 1.92),
            Self::Hunter | Self::HunterCommand => (2.75, 1.44),
            Self::HunterLaser => (2.48, 1.44),
            Self::MissileTank => (1.12, 1.52),
            _ => return None,
        };
        Some(vec3(reach, height, 0.))
    }
}

impl Hull {
    fn tube(&mut self, centre: Vec3, length: f32, radius: f32, color: u32) {
        self.add(
            Cylinder::new(radius, length).mesh().resolution(12).build(),
            Transform::from_translation(centre).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            color,
        );
    }

    fn slope(&mut self, centre: Vec3, size: Vec3, color: u32) {
        self.add(
            ConicalFrustum {
                radius_top: 0.38,
                radius_bottom: 0.5,
                height: 1.,
            }
            .mesh()
            .resolution(8)
            .build(),
            Transform::from_translation(centre).with_scale(size),
            color,
        );
    }
}

pub(super) fn build(kind: Kind, paint: u32, light: u32) -> Parts {
    let mut hull = Hull::default();
    let mut mount = Hull::default();
    let mut gun = Hull::default();
    let tip = kind.tank_muzzle().unwrap();
    match kind {
        Kind::Behemoth => {
            behemoth(&mut hull, paint, light);
            siege_turret(&mut mount, &mut gun, tip, paint, light);
        }
        Kind::Hunter | Kind::HunterCommand | Kind::HunterLaser | Kind::MissileTank => {
            vanguard(&mut hull, paint, light);
            vanguard_turret(&mut mount, &mut gun, kind, tip, paint, light);
        }
        _ => {
            hull.titan(paint, light);
            mount.collar(vec3(0., 2., 0.), 0.83, 0.28, DARK);
            mount.panel([-0.09, 2.15, 0.], [1.68, 0.42, 1.36], paint);
            mount.panel([-0.28, 2.4, 0.], [0.92, 0.08, 0.21], BONE);
            mount.collar(vec3(-0.33, 2.43, -0.35), 0.23, 0.19, GUNMETAL);
            mount.panel([0.75, 2.18, 0.], [0.57, 0.4, 0.58], GUNMETAL);
            if kind == Kind::BastionCommand {
                mount.panel([-0.59, 2.65, 0.42], [0.13, 0.69, 0.12], DARK);
                mount.panel([-0.59, 3., 0.42], [0.28, 0.23, 0.85], BONE);
                mount.panel([-0.44, 3., 0.42], [0.05, 0.12, 0.66], light);
            }
            bastion_gun(&mut gun, kind, tip, paint);
        }
    }
    Parts {
        body: hull.0.unwrap(),
        mount: mount.0,
        barrel: gun.0,
    }
}

// Full-length armoured track skirts, a split ram and two outboard laser
// stations give the super-heavy a wide, uninterrupted silhouette.
fn behemoth(hull: &mut Hull, paint: u32, light: u32) {
    hull.panel([-0.1, 0.62, 0.], [3.22, 0.79, 2.56], DARK);
    hull.panel([-0.16, 1.04, 0.], [3.2, 0.55, 2.28], GUNMETAL);
    hull.slope(vec3(0., 1.32, 0.), vec3(3.07, 0.39, 2.65), paint);
    hull.collar(vec3(0., 1.53, 0.), 1.01, 0.15, DARK);
    for side in [-1., 1.] {
        let z = side * 1.22;
        hull.panel([0., 0.46, z], [3.32, 0.92, 0.74], DARK);
        for end in [-1., 1.] {
            hull.plate(
                vec3(1.65 * end, 0.54, z),
                vec3(0.41, 0.88, 0.73),
                Quat::from_rotation_z(-end * 0.35),
                DARK,
            );
        }
        for i in -3_i32..=3 {
            let x = i as f32 * 0.46;
            hull.add(
                Cylinder::new(0.208, 0.06).mesh().resolution(10).build(),
                Transform::from_xyz(x, 0.34, 1.59 * side)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                GUNMETAL,
            );
            hull.panel(
                [x, 0.79, side * 1.58],
                [0.425, 0.49, 0.11],
                if i.abs() == 2 { BONE } else { paint },
            );
        }
        hull.panel([0., 1.03, z], [3.69, 0.28, 0.78], STEEL);
        hull.panel([-0.43, 1.19, z], [2.64, 0.19, 0.71], paint);
        for i in 0..5 {
            hull.panel([-1.56 + 0.14 * i as f32, 1.3, z], [0.093, 0.08, 0.51], DARK);
        }
        hull.panel([-1.69, 1.21, 0.58 * side], [0.26, 0.25, 0.53], DARK);
        hull.panel([-1.83, 1.21, 0.58 * side], [0.04, 0.11, 0.4], EMBER);
        let ram = vec3(1.72, 0.69, 0.46 * side);
        let tilt = Quat::from_rotation_y(side * 0.21) * Quat::from_rotation_z(0.16);
        hull.plate(ram, vec3(0.29, 1.08, 0.99), tilt, STEEL);
        hull.plate(
            ram + tilt * vec3(0.16, 0.32, 0.),
            vec3(0.06, 0.21, 0.84),
            tilt,
            paint,
        );
        for dz in [-0.31, 0., 0.31] {
            hull.plate(
                ram + tilt * vec3(0.16, -0.26, dz),
                vec3(0.11, 0.62, 0.14),
                tilt,
                GUNMETAL,
            );
        }
        // Tread shoes wrap around the sloped leading ends.
        let rake = Quat::from_rotation_z(-0.35);
        for i in 0..4 {
            hull.plate(
                vec3(1.65, 0.54, z) + rake * vec3(0.21, -0.32 + 0.18 * i as f32, 0.),
                vec3(0.05, 0.09, 0.65),
                rake,
                GUNMETAL,
            );
        }
        hull.panel([1.82, 1.04, z], [0.12, 0.18, 0.52], DARK);
        hull.panel([1.89, 1.04, z], [0.04, 0.09, 0.37], light);
        // Keep the sponsons below the main gun throughout its traverse.
        hull.collar(vec3(1.2, 1.22, z), 0.38, 0.12, DARK);
        hull.slope(vec3(1.2, 1.37, z), vec3(0.78, 0.24, 0.71), paint);
        hull.tube(vec3(1.71, 1.37, z), 0.69, 0.105, GUNMETAL);
        hull.tube(vec3(2., 1.37, z), 0.15, 0.14, STEEL);
        hull.tube(vec3(2.08, 1.37, z), 0.03, 0.085, light);
        hull.panel([1.18, 1.505, z], [0.13, 0.04, 0.46], BONE);
    }
}

fn siege_turret(mount: &mut Hull, gun: &mut Hull, tip: Vec3, paint: u32, light: u32) {
    mount.slope(vec3(-0.11, 1.87, 0.), vec3(2.47, 0.56, 2.16), paint);
    mount.panel([0.68, tip.y, 0.], [0.84, 0.59, 0.76], DARK);
    mount.tube(vec3(1.02, tip.y, 0.), 0.43, 0.35, STEEL);
    for side in [-1., 1.] {
        let z = 0.64 * side;
        mount.plate(
            vec3(0.19, 1.94, z),
            vec3(1.29, 0.43, 0.42),
            Quat::from_rotation_y(0.31 * side),
            GUNMETAL,
        );
        mount.plate(
            vec3(0.19, 2.17, z),
            vec3(1.16, 0.08, 0.34),
            Quat::from_rotation_y(0.31 * side),
            paint,
        );
        mount.panel([-0.13, 2.22, z + side * 0.1], [0.17, 0.04, 0.34], BONE);
        mount.panel([0.83, 1.99, 0.49 * side], [0.08, 0.1, 0.21], light);
    }
    // Recessed mortar well and a raised observation cupola.
    let well = vec3(-0.45, 2.16, -0.27);
    mount.collar(well, 0.37, 0.18, STEEL);
    mount.collar(well + Vec3::Y * 0.1, 0.27, 0.03, DARK);
    mount.collar(vec3(-0.39, 2.24, 0.32), 0.29, 0.23, DARK);
    mount.collar(vec3(-0.39, 2.33, 0.32), 0.31, 0.07, light);
    mount.slope(vec3(-0.39, 2.44, 0.32), vec3(0.72, 0.16, 0.72), paint);
    mount.tube(vec3(0.05, 2.43, 0.32), 0.56, 0.059, GUNMETAL);
    mount.panel([-0.41, 2.54, 0.32], [0.12, 0.05, 0.34], BONE);
    for x in [0.41, 0.64] {
        for side in [-1., 1.] {
            mount.plate(
                vec3(x, 2.23, side * 0.13),
                vec3(0.095, 0.04, 0.32),
                Quat::from_rotation_y(-side * 0.53),
                BONE,
            );
        }
    }

    // Reinforced sleeve, vented brake and a dark bore.
    for (back, length, radius, color) in [
        (1.09, 1.96, 0.18, GUNMETAL),
        (1.39, 0.75, 0.245, paint),
        (1.05, 0.12, 0.25, BONE),
        (0.44, 0.13, 0.22, STEEL),
        (0.22, 0.38, 0.275, DARK),
        (0.05, 0.08, 0.285, STEEL),
        (0.01, 0.02, 0.187, 0x080d15),
    ] {
        gun.tube(tip - Vec3::X * back, length, radius, color);
    }
    for back in [0.18, 0.31] {
        gun.panel((tip - Vec3::X * back).into(), [0.055, 0.12, 0.56], GUNMETAL);
    }
}

fn bastion_gun(gun: &mut Hull, kind: Kind, tip: Vec3, paint: u32) {
    match kind {
        Kind::BastionHunter => {
            gun.tube(tip - Vec3::X * 1.28, 2.54, 0.1, STEEL);
            gun.tube(tip - Vec3::X * 1.9, 0.87, 0.15, paint);
            gun.panel((tip - Vec3::X * 0.19).into(), [0.38, 0.24, 0.43], DARK);
            gun.panel((tip - Vec3::X * 0.31).into(), [0.08, 0.25, 0.44], BONE);
        }
        Kind::BastionRotary => {
            for i in 0..6 {
                let (y, z) = (i as f32 * std::f32::consts::TAU / 6.).sin_cos();
                gun.tube(tip + vec3(-0.83, y * 0.18, z * 0.18), 1.66, 0.067, STEEL);
            }
            for back in [0.22, 1.03] {
                gun.tube(tip - Vec3::X * back, 0.14, 0.28, DARK);
            }
        }
        Kind::BastionSiege => {
            gun.tube(tip - Vec3::X * 0.56, 1.06, 0.34, GUNMETAL);
            gun.tube(tip - Vec3::X * 0.19, 0.31, 0.43, paint);
            gun.tube(tip - Vec3::X * 0.055, 0.07, 0.44, STEEL);
            gun.tube(tip - Vec3::X * 0.02, 0.04, 0.31, DARK);
        }
        _ => {
            gun.panel([1.65, 2.18, 0.], [2.23, 0.19, 0.19], STEEL);
            gun.panel([2.58, 2.18, 0.], [0.39, 0.27, 0.27], DARK);
            gun.panel([2.41, 2.18, 0.], [0.08, 0.28, 0.28], BONE);
        }
    }
}

// A low wedge between swept track housings, with a lit channel on each shoulder.
fn vanguard(hull: &mut Hull, paint: u32, light: u32) {
    hull.panel([-0.25, 0.55, 0.], [2.89, 0.66, 1.63], DARK);
    hull.slope(vec3(-0.1, 0.88, 0.), vec3(3.6, 0.56, 2.18), paint);
    hull.collar(vec3(0., 1.14, 0.), 0.76, 0.17, GUNMETAL);
    for side in [-1., 1.] {
        let turn = Quat::from_rotation_y(side * 0.22);
        let z = side * 1.02;
        hull.plate(vec3(0., 0.36, z), vec3(3.45, 0.72, 0.51), turn, DARK);
        hull.plate(vec3(0., 0.76, z), vec3(3.63, 0.33, 0.59), turn, paint);
        hull.plate(vec3(0., 0.94, z), vec3(3.26, 0.075, 0.17), turn, GLASS);
        hull.plate(
            vec3(0.85, 0.99, z - side * 0.19),
            vec3(1.43, 0.04, 0.084),
            turn,
            light,
        );
        hull.plate(
            vec3(-1.2, 0.96, side * 1.29),
            vec3(0.23, 0.12, 0.61),
            turn,
            BONE,
        );
        hull.plate(
            vec3(1.47, 0.65, side * 0.69),
            vec3(0.96, 0.2, 0.58),
            turn * Quat::from_rotation_z(-0.54),
            STEEL,
        );
        hull.panel([-1.59, 0.89, 0.55 * side], [0.24, 0.22, 0.39], GUNMETAL);
    }
}

fn vanguard_turret(
    mount: &mut Hull,
    gun: &mut Hull,
    kind: Kind,
    tip: Vec3,
    paint: u32,
    light: u32,
) {
    mount.slope(vec3(-0.11, 1.39, 0.), vec3(2.19, 0.46, 1.75), paint);
    mount.panel([-0.25, 1.64, 0.], [1.1, 0.1, 0.36], GLASS);
    mount.panel([0.24, 1.7, 0.], [0.13, 0.05, 0.36], light);
    if kind == Kind::MissileTank {
        for side in [-1., 1.] {
            let z = side * 0.59;
            mount.panel([-0.32, 1.52, z], [1.67, 0.78, 0.81], paint);
            mount.panel([-0.65, 1.93, z], [0.26, 0.07, 0.8], BONE);
            gun.panel([0.64, 1.52, z], [0.76, 0.7, 0.72], DARK);
            for y in [1.36, 1.68] {
                for dz in [-0.16, 0.16] {
                    gun.tube(vec3(tip.x - 0.1, y, z + dz), 0.18, 0.125, STEEL);
                    gun.tube(vec3(tip.x - 0.08, y, z + dz), 0.16, 0.082, DARK);
                }
            }
        }
        return;
    }
    mount.panel([0.69, 1.44, 0.], [0.67, 0.42, 0.64], DARK);
    if kind == Kind::HunterCommand {
        mount.collar(vec3(-0.6, 1.69, 0.), 0.32, 0.24, BONE);
        for side in [-1., 1.] {
            mount.panel([-0.65, 2., 0.36 * side], [0.055, 1.04, 0.055], GUNMETAL);
            mount.panel([-0.65, 2.53, 0.36 * side], [0.09, 0.11, 0.09], light);
        }
    }
    if kind == Kind::HunterLaser {
        gun.panel((tip - Vec3::X * 0.84).into(), [1.68, 0.12, 0.19], light);
        for side in [-1., 1.] {
            gun.panel(
                (tip + vec3(-0.88, 0., 0.19 * side)).into(),
                [1.7, 0.25, 0.19],
                STEEL,
            );
            for back in [0.32, 0.58, 0.84] {
                gun.panel(
                    (tip + vec3(-back, 0., 0.21 * side)).into(),
                    [0.12, 0.35, 0.27],
                    paint,
                );
            }
        }
    } else {
        gun.tube(tip - Vec3::X, 2., 0.12, STEEL);
        gun.tube(tip - Vec3::X * 0.2, 0.36, 0.17, DARK);
        gun.tube(tip - Vec3::X * 0.026, 0.05, 0.1, light);
    }
}
