//! Tanks face +X. The turret turns about the hull origin and the gun
//! slides independently inside the mantlet.
use super::*;

#[test]
fn carrier_track_housings_have_no_fixed_shoes_over_the_moving_links() {
    let body = parts(0, Kind::Carrier, None).body;
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(
        points
            .iter()
            .all(|[x, y, z]| { *y > 0.7 || z.abs() < 1. || x.abs() <= 3.72 / 2. + 0.001 })
    );
}

#[test]
fn all_four_bastion_track_pods_touch_the_ground() {
    for kind in [Kind::Titan, Kind::Battery] {
        let body = parts(0, kind, None).body;
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(points.iter().all(|p| p[1] >= -0.001));
        for end in [-1., 1.] {
            for side in [-1., 1.] {
                assert!(
                    points
                        .iter()
                        .any(|[x, y, z]| x * end > 1. && z * side > 1. && *y < 0.001),
                    "{kind:?} floats at end {end}, side {side}"
                );
            }
        }
    }
}

#[test]
fn hunter_recognition_bands_fit_on_the_top_of_each_swept_fender() {
    let body = parts(0, Kind::Hunter, None).body;
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    for side in [-1., 1.] {
        let unrotate = Quat::from_rotation_y(-side * 0.22);
        let band = points
            .iter()
            .map(|&p| unrotate * (Vec3::from(p) - Vec3::Z * (side * 1.02)))
            .filter(|p| (p.x + 1.21).abs() < 0.15 && p.y > 0.93 && p.z.abs() <= 0.355)
            .map(|p| p.z.abs())
            .fold(0., f32::max);
        let half_width = 0.71 * 0.5 - 0.123;
        assert!(band > 0.15 && band <= half_width, "half width {band}");
    }
}

#[test]
fn guns_clear_the_outer_deck_through_a_full_traverse() {
    fn outer_heights(mesh: &Mesh) -> impl Iterator<Item = f32> + '_ {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .filter(|[x, _, z]| x * x + z * z > 1.)
            .map(|p| p[1])
    }
    for kind in KINDS.into_iter().filter(|k| k.tank_muzzle().is_some()) {
        let parts = parts(0, kind, None);
        // Rotation about the vertical axis preserves height and radius.
        let deck = outer_heights(&parts.body).fold(f32::NEG_INFINITY, f32::max);
        let gun = outer_heights(parts.barrel.as_ref().unwrap()).fold(f32::INFINITY, f32::min);
        assert!(gun > deck, "{kind:?} gun at {gun} clips the deck at {deck}");
    }
}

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
    const CORNER_CUT: f32 = 0.51;

    // Clipped corners keep the three-quarter silhouette readable. The
    // tread casing uses the same profile on its side, without a taper.
    pub(super) fn armour(&mut self, p: Vec3, size: Vec3, turn: Quat, inset: f32, paint: u32) {
        let ring = |y, bevel: f32| {
            let x = size.x * 0.5 - bevel;
            let z = size.z * 0.5 - bevel;
            let cut = x.min(z) * Self::CORNER_CUT;
            [
                (x, z - cut),
                (x, cut - z),
                (x - cut, -z),
                (cut - x, -z),
                (-x, cut - z),
                (-x, z - cut),
                (cut - x, z),
                (x - cut, z),
            ]
            .map(|(x, z)| p + turn * vec3(x, y, z))
        };
        let bottom = ring(-size.y * 0.5, 0.);
        let top = ring(size.y * 0.5, inset);
        let sides = (0..8).flat_map(|i| {
            let j = (i + 1) % 8;
            [[bottom[i], bottom[j], top[j]], [top[j], top[i], bottom[i]]]
        });
        let caps = (1..7).flat_map(|i| {
            [
                [bottom[0], bottom[i + 1], bottom[i]],
                [top[0], top[i], top[i + 1]],
            ]
        });
        self.facets(sides.chain(caps), paint);
    }

    pub(super) fn radiator(&mut self, p: Vec3, radius: f32) {
        self.collar(p, radius, 0.065, STEEL);
        self.collar(p + Vec3::Y * 0.024, radius * 0.85, 0.04, DARK);
        for n in -2..=2 {
            let u = n as f32 * 0.30;
            let width = (0.68 - u * u).sqrt();
            self.panel(
                (p + vec3(radius * u, 0.054, 0.)).into(),
                [0.13 * radius, 0.03, width * radius * 2.],
                GUNMETAL,
            );
        }
    }

    pub(super) fn tube(&mut self, centre: Vec3, length: f32, radius: f32, color: u32) {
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

pub(super) fn build(kind: Kind, paint: u32, light: u32, mut hull: Hull) -> Parts {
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
            bastion_turret(&mut mount, kind, paint, light);
            bastion_gun(&mut gun, kind, tip, paint);
        }
    }
    Parts {
        body: hull.0.unwrap(),
        mount: mount.0,
        barrel: gun.0,
    }
}

fn bastion_turret(mount: &mut Hull, kind: Kind, paint: u32, light: u32) {
    mount.collar(vec3(0., 1.89, 0.), 0.87, 0.18, DARK);
    mount.armour(
        vec3(-0.13, 2.155, 0.),
        vec3(2.1, 0.47, 1.5),
        Quat::IDENTITY,
        0.135,
        paint,
    );
    mount.tube(vec3(0.79, 2.18, 0.), 0.54, 0.33, GUNMETAL);
    mount.tube(vec3(1.04, 2.18, 0.), 0.17, 0.28, DARK);
    for side in [-1., 1.] {
        let cheek = vec3(0.38, 2.16, 0.62 * side);
        let turn = Quat::from_rotation_y(0.39 * side);
        mount.armour(cheek, vec3(1.15, 0.49, 0.47), turn, 0.09, GUNMETAL);
        mount.plate(
            cheek + turn * vec3(-0.06, 0.26, 0.),
            vec3(0.81, 0.052, 0.28),
            turn,
            paint,
        );
        mount.plate(
            cheek + turn * vec3(-0.26, 0.29, 0.),
            vec3(0.13, 0.028, 0.29),
            turn,
            BONE,
        );
        mount.plate(
            cheek + turn * vec3(0.54, -0.08, 0.),
            vec3(0.07, 0.06, 0.22),
            turn,
            light,
        );
        // Stowage bins at either end of the bustle.
        let z = 0.75 * side;
        mount.panel([-0.59, 2.09, z], [0.61, 0.29, 0.29], GUNMETAL);
        mount.panel([-0.59, 2.26, z], [0.65, 0.07, 0.3], STEEL);
        mount.panel([-0.48, 2.1, z], [0.075, 0.41, 0.32], DARK);
    }
    mount.panel([-0.31, 2.405, 0.], [1.14, 0.047, 0.135], BONE);
    let hatch = vec3(-0.38, 2.41, -0.36);
    mount.collar(hatch, 0.27, 0.13, GUNMETAL);
    mount.collar(hatch + Vec3::Y * 0.08, 0.22, 0.06, paint);
    mount.panel([-0.53, 2.51, -0.36], [0.07, 0.067, 0.25], STEEL);
    mount.panel([-0.11, 2.47, 0.33], [0.31, 0.21, 0.37], GLASS);
    mount.panel([0.055, 2.48, 0.33], [0.036, 0.074, 0.24], light);
    mount.panel([-0.095, 2.575, 0.33], [0.38, 0.041, 0.42], STEEL);
    if kind == Kind::BastionCommand {
        mount.collar(vec3(-0.65, 2.64, 0.35), 0.12, 0.6, DARK);
        mount.panel([-0.65, 3., 0.35], [0.28, 0.23, 0.85], BONE);
        mount.panel([-0.5, 3., 0.35], [0.05, 0.12, 0.66], light);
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
        for i in -3_i32..=3 {
            let x = i as f32 * 0.46;
            hull.panel(
                [x, 0.79, side * 1.58],
                [0.425, 0.49, 0.11],
                if i.abs() == 2 { BONE } else { paint },
            );
        }
        hull.armour(
            vec3(0., 1.03, z),
            vec3(3.82, 0.28, 0.78),
            Quat::IDENTITY,
            0.07,
            STEEL,
        );
        hull.armour(
            vec3(-0.43, 1.19, z),
            vec3(2.64, 0.19, 0.71),
            Quat::IDENTITY,
            0.055,
            paint,
        );
        hull.radiator(vec3(-1.46, 1.316, side * 0.56), 0.23);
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
        hull.panel([1.87, 1.04, z], [0.14, 0.18, 0.52], DARK);
        hull.panel([1.95, 1.04, z], [0.04, 0.09, 0.37], light);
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
            gun.tube(tip - Vec3::X * 1.13, 1.93, 0.105, STEEL);
            gun.tube(tip - Vec3::X * 1.45, 0.71, 0.169, paint);
            gun.tube(tip - Vec3::X * 1.12, 0.083, 0.18, GUNMETAL);
            gun.tube(tip - Vec3::X * 0.21, 0.39, 0.165, DARK);
            gun.tube(tip - Vec3::X * 0.36, 0.08, 0.172, BONE);
            gun.tube(tip - Vec3::X * 0.052, 0.09, 0.176, STEEL);
            gun.tube(tip - Vec3::X * 0.011, 0.022, 0.119, 0x080d15);
        }
    }
}

// A low wedge between swept track housings, with a lit channel on each shoulder.
fn vanguard(hull: &mut Hull, paint: u32, light: u32) {
    hull.armour(
        vec3(-0.25, 0.55, 0.),
        vec3(2.89, 0.66, 1.87),
        Quat::IDENTITY,
        0.08,
        DARK,
    );
    hull.slope(vec3(-0.1, 0.88, 0.), vec3(3.6, 0.56, 2.18), paint);
    hull.collar(vec3(0., 1.14, 0.), 0.76, 0.17, GUNMETAL);
    for side in [-1., 1.] {
        let turn = Quat::from_rotation_y(side * 0.22);
        let pod = vec3(0., 0., side * 1.02);
        let at = |x, y, z| pod + turn * vec3(x, y, side * z);
        hull.armour(at(0., 0.74, 0.), vec3(3.68, 0.38, 0.71), turn, 0.123, paint);
        hull.plate(at(0.3, 0.94, 0.), vec3(2.66, 0.075, 0.17), turn, GLASS);
        hull.plate(at(0.83, 0.985, 0.), vec3(1.43, 0.04, 0.084), turn, light);
        // The identification band lies flush on the flat above the bevel.
        hull.plate(at(-1.21, 0.931, 0.), vec3(0.21, 0.022, 0.43), turn, BONE);
        for x in [-0.82, -0.58, -0.34, -0.1] {
            hull.plate(at(x, 0.968, 0.), vec3(0.12, 0.067, 0.43), turn, GUNMETAL);
        }
        for x in [-1.28, -0.64, 0., 0.64, 1.28] {
            hull.plate(at(x, 0.56, 0.31), vec3(0.58, 0.23, 0.073), turn, GUNMETAL);
        }
        let nose = at(1.79, 0.74, 0.);
        let rake = turn * Quat::from_rotation_z(0.313);
        hull.plate(nose, vec3(0.105, 0.37, 0.39), rake, GUNMETAL);
        hull.plate(
            nose + rake * Vec3::X * 0.056,
            vec3(0.04, 0.085, 0.29),
            rake,
            light,
        );
        hull.panel([-1.45, 0.84, 0.67 * side], [0.48, 0.24, 0.57], GUNMETAL);
        hull.panel([-1.7, 0.85, 0.67 * side], [0.064, 0.16, 0.44], DARK);
        hull.panel([-1.74, 0.87, 0.67 * side], [0.032, 0.055, 0.34], EMBER);
        hull.radiator(vec3(-1.48, 0.956, 0.68 * side), 0.215);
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
            let centre = vec3(-0.32, 1.52, z);
            mount.armour(
                centre,
                vec3(1.67, 0.78, 0.81),
                Quat::from_rotation_x(FRAC_PI_2 * side),
                0.085,
                paint,
            );
            mount.panel([-0.65, 1.93, z], [0.2, 0.07, 0.72], BONE);
            for x in [-0.29, -0.07, 0.15] {
                mount.panel([x, 1.912, z], [0.096, 0.055, 0.49], GUNMETAL);
            }
            mount.panel([-1.146, 1.52, z], [0.083, 0.38, 0.61], GUNMETAL);
            mount.panel([-1.19, 1.52, z], [0.036, 0.14, 0.43], DARK);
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
    mount.armour(
        vec3(0.69, 1.44, 0.),
        vec3(0.76, 0.46, 0.64),
        Quat::IDENTITY,
        0.1,
        DARK,
    );
    for side in [-1., 1.] {
        let cheek = vec3(0.26, 1.464, 0.53 * side);
        let sweep = Quat::from_rotation_y(0.49 * side);
        mount.armour(cheek, vec3(1.07, 0.32, 0.39), sweep, 0.065, GUNMETAL);
        mount.plate(cheek + Vec3::Y * 0.16, vec3(0.79, 0.06, 0.21), sweep, paint);
        mount.plate(
            cheek + sweep * vec3(0.28, 0.196, 0.),
            vec3(0.12, 0.028, 0.22),
            sweep,
            BONE,
        );
    }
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
        gun.tube(tip - Vec3::X * 1.1, 1.78, 0.12, STEEL);
        gun.tube(tip - Vec3::X * 1.54, 0.69, 0.161, GUNMETAL);
        gun.tube(tip - Vec3::X * 1.24, 0.078, 0.166, light);
        gun.tube(tip - Vec3::X * 0.2, 0.36, 0.17, DARK);
        gun.tube(tip - Vec3::X * 0.026, 0.052, 0.102, light);
    }
}
