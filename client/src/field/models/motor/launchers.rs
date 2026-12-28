//! Six sloping canisters traverse on the centre pedestal. Radar carriers
//! keep the space above the roof clear for their rotating search panel.
use super::*;

fn search(a: &Action) -> Transform {
    let watch = if a.aimed {
        0.
    } else {
        0.26 * (a.time * 0.91).sin() * (1. - a.speed.abs())
    };
    pivot(
        vec3(-0.456, 1.757, 0.),
        Quat::from_rotation_y(-a.yaw + watch),
    )
}

fn elevate(a: &Action) -> Transform {
    let pitch = (a.pitch - 0.36).clamp(-0.13, 0.096);
    search(a) * pivot(vec3(-0.362, 2.373, 0.), Quat::from_rotation_z(pitch))
}

// Each spent cell retains its metal rim and a recessed dark bore. Only
// the missile nose disappears. Its launch point remains on the elevating rack.
fn missile<const N: usize, const COUNT: usize>(a: &Action) -> Transform {
    if (a.load * COUNT as f32).round() as usize + N < COUNT {
        Transform::from_scale(Vec3::ZERO)
    } else {
        elevate(a)
    }
}

fn cell(out: &mut Outfit, tip: Vec3, bank: Quat, light: u32, show: fn(&Action) -> Transform) {
    let cylinder = |rim: &mut Hull, x: f32, r: f32, d: f32, color: u32| {
        rim.add(
            Cylinder::new(r, d).mesh().resolution(12).build(),
            Transform::from_translation(tip + bank * Vec3::X * x)
                .with_rotation(bank * Quat::from_rotation_z(-FRAC_PI_2)),
            color,
        );
    };
    let mut rim = Hull::default();
    cylinder(&mut rim, -0.056, 0.142, 0.09, STEEL);
    cylinder(&mut rim, -0.019, 0.124, 0.038, DARK);
    cylinder(&mut rim, -0.008, 0.073, 0.018, 0x10171b);
    out.add(rim.0.unwrap(), 0, Some(tip), elevate);
    let mut round = Hull::default();
    cylinder(&mut round, 0.018, 0.096, 0.058, BONE);
    cylinder(&mut round, 0.052, 0.073, 0.034, light);
    out.add(round.0.unwrap(), 0, None, show);
}

// The blast vane on the firing bank rises about the front bracket.
// Its stop sits on the rotating and elevating part of the launcher.
fn fin<const RIGHT: bool>(a: &Action) -> Transform {
    let side = if RIGHT { 1. } else { -1. };
    let bank = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.41 * side);
    let hinge = vec3(-0.362, 2.373, 1.004 * side) + bank * vec3(-0.066, 0.352, -0.344 * side);
    let travel = if a.index % 2 == usize::from(RIGHT) {
        let t = (a.age / 0.64).clamp(0., 1.);
        (t / 0.12).min(1.) * (1. - t).powi(2)
    } else {
        0.
    };
    elevate(a) * pivot(hinge, Quat::from_axis_angle(bank * Vec3::Z, -0.98 * travel))
}

pub(super) fn array(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    let mut pedestal = Hull::default();
    pedestal.array_pedestal(paint, light);
    let mut carrier = Hull::default();
    if u.air_defence == Some(AirDefence::Guided) {
        carrier.array_banks(paint, light);
        // Only the Vanguard installation carries splitter fins.
        if u.id == "vanguard_skyguard" {
            for side in [-1., 1.] {
                let turn = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.41 * side);
                let p = vec3(-0.362, 2.373, 1.004 * side);
                let mut vane = Hull::default();
                vane.armour(
                    p + turn * vec3(-0.438, 0.474, -0.344 * side),
                    vec3(0.826, 0.262, 0.114),
                    turn,
                    0.043,
                    paint,
                );
                vane.plate(
                    p + turn * vec3(-0.438, 0.614, -0.344 * side),
                    vec3(0.554, 0.055, 0.127),
                    turn,
                    BONE,
                );
                out.add(
                    vane.0.unwrap(),
                    0,
                    None,
                    if side > 0. { fin::<true> } else { fin::<false> },
                );
            }
        }
        // Datalink blade and receiver on the aiming head.
        pedestal.collar(vec3(-0.455, 3.092, 0.), 0.177, 0.096, GUNMETAL);
        pedestal.armour(
            vec3(-0.443, 3.223, 0.),
            vec3(0.19, 0.206, 0.94),
            Quat::IDENTITY,
            0.037,
            paint,
        );
        for z in [-0.31, 0., 0.31] {
            pedestal.panel([-0.342, 3.241, z], [0.029, 0.091, 0.256], GLASS);
        }
    }
    out.add(pedestal.0.unwrap(), 0, None, search);
    if u.air_defence == Some(AirDefence::Guided) {
        let show: [fn(&Action) -> Transform; 6] = [
            missile::<0, 6>,
            missile::<1, 6>,
            missile::<2, 6>,
            missile::<3, 6>,
            missile::<4, 6>,
            missile::<5, 6>,
        ];
        for (i, z) in [0., -0.337, 0.337].into_iter().enumerate() {
            for (j, side) in [-1., 1.].into_iter().enumerate() {
                let bank = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.41 * side);
                let tube = vec3(-0.362, 2.373, 1.004 * side) + bank * vec3(0., 0.11, z);
                cell(
                    out,
                    tube + bank * Vec3::X * 1.328,
                    bank,
                    light,
                    show[i * 2 + j],
                );
            }
        }
    } else {
        // Sunflare has two short twin heat-seeker pods. They sit closer
        // together and lack the long bracing bands of the guided battery.
        let show: [fn(&Action) -> Transform; 4] = [
            missile::<0, 4>,
            missile::<1, 4>,
            missile::<2, 4>,
            missile::<3, 4>,
        ];
        for (j, side) in [-1., 1.].into_iter().enumerate() {
            let p = vec3(-0.362, 2.373, 0.813 * side);
            let q = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(-0.16 * side);
            carrier.limb(vec3(-0.456, 2.05, 0.), p, 0.264, 0.294, STEEL);
            carrier.armour(p, vec3(1.45, 0.531, 0.864), q, 0.083, paint);
            for dx in [-0.498, 0.498] {
                carrier.plate(p + q * Vec3::X * dx, vec3(0.084, 0.568, 0.883), q, GUNMETAL);
            }
            carrier.plate(
                p + q * vec3(0., 0.271, 0.),
                vec3(0.814, 0.044, 0.198),
                q,
                BONE,
            );
            for (i, z) in [-0.206, 0.206].into_iter().enumerate() {
                let tube = p + q * Vec3::Z * z;
                carrier.add(
                    Cylinder::new(0.183, 1.744).mesh().resolution(10).build(),
                    Transform::from_translation(tube)
                        .with_rotation(q * Quat::from_rotation_z(-FRAC_PI_2)),
                    DARK,
                );
                cell(out, tube + q * Vec3::X * 0.943, q, light, show[i * 2 + j]);
            }
        }
    }
    out.add(carrier.0.unwrap(), 0, None, elevate);
}

fn lid<const RIGHT: bool>(a: &Action) -> Transform {
    let s = if RIGHT { 1. } else { -1. };
    let open = if usize::from(RIGHT) == a.index / 2 {
        (1. - a.age * 1.8).clamp(0., 1.).sqrt()
    } else {
        0.
    };
    pivot(
        vec3(-1.029, 1.891, 1.254 * s),
        Quat::from_rotation_x(s * 1.65 * open),
    )
}

// Zenith's shutter clears its seals before sliding outboard. Keep
// the opening clear through ignition, then return gently to the seat.
fn shutter<const RIGHT: bool>(a: &Action) -> Transform {
    if usize::from(RIGHT) != a.index / 2 {
        return Transform::IDENTITY;
    }
    let t = ((0.69 - a.age) / 0.49).clamp(0., 1.);
    let open = t * t * (3. - 2. * t);
    let side = if RIGHT { 1. } else { -1. };
    Transform::from_xyz(0., 0.048 * (open * 4.).min(1.), side * 0.413 * open)
}

pub(super) fn radar(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    let mut racks = Hull::default();
    let split = u.id == "vanguard_zenith";
    let mut head = Hull::default();
    for (height, radius, depth, color) in [
        (1.603, 0.419, 0.254, STEEL),
        (1.789, 0.347, 0.153, paint),
        (2.093, 0.173, 0.519, GUNMETAL),
        (2.282, 0.219, 0.124, DARK),
    ] {
        racks.collar(vec3(-0.4, height, 0.), radius, depth, color);
    }
    head.collar(vec3(-0.4, 2.374, 0.), 0.289, 0.146, paint);
    for side in [-1., 1.] {
        let turn = Quat::from_rotation_y(if split { -0.638 * side } else { 0. })
            * Quat::from_rotation_z(0.157);
        let at = |x, y, z| {
            vec3(if split { -0.046 } else { -0.4 }, 2.936, 0.) + turn * vec3(x, y, side * z)
        };
        let length = if split { 1.846 } else { 1.729 };
        head.armour(
            at(0., 0., length * 0.5),
            vec3(1.247, 0.206, length),
            turn * Quat::from_rotation_z(-FRAC_PI_2),
            0.043,
            paint,
        );
        head.plate(
            at(0.102, 0., length * 0.5),
            vec3(0.054, 1.063, length - 0.086),
            turn,
            DARK,
        );
        for row in [-1., 1.] {
            for i in 0..4 {
                let z = 0.25 + i as f32 * (length - 0.107) * 0.25;
                head.plate(
                    at(0.138, 0.255 * row, z),
                    vec3(0.029, 0.481, 0.383),
                    turn,
                    if i == usize::from(split) {
                        light
                    } else {
                        GLASS
                    },
                );
            }
        }
        head.plate(
            at(0., 0.569, length - 0.216),
            vec3(0.224, 0.108, 0.101),
            turn,
            BONE,
        );
        head.plate(
            at(-0.128, 0., length - 0.374),
            vec3(0.119, 1.153, 0.119),
            turn,
            STEEL,
        );
        head.limb(
            vec3(-0.4, 2.398, 0.),
            at(-0.146, 0.217, length - 0.359),
            0.089,
            0.089,
            STEEL,
        );
        for i in -2..=2 {
            head.plate(
                at(-0.124, i as f32 * 0.111, 0.498),
                vec3(0.089, 0.061, 0.717),
                turn,
                GUNMETAL,
            );
        }
    }
    if split {
        head.armour(
            vec3(-0.303, 2.547, 0.),
            vec3(0.533, 0.274, 0.422),
            Quat::IDENTITY,
            0.063,
            GUNMETAL,
        );
    }
    out.parts.mount = Some(head.0.unwrap());
    for side in [-1., 1.] {
        // Reinforce the case below the hinge. The horizon's pale band and
        // the Zenith's ribbed shroud are visible even during a radar sweep.
        let case = vec3(-1.028, 1.569, side * 1.322);
        if u.id == "sdf_horizon" {
            racks.plate(case, vec3(0.893, 0.209, 0.081), Quat::IDENTITY, GUNMETAL);
            for x in [-0.258, 0., 0.258] {
                racks.plate(
                    case + vec3(x, 0., side * 0.048),
                    vec3(0.105, 0.229, 0.029),
                    Quat::from_rotation_z(-0.46),
                    BONE,
                );
            }
        } else {
            racks.armour(
                case,
                vec3(0.893, 0.388, 0.154),
                Quat::IDENTITY,
                0.041,
                GUNMETAL,
            );
            for x in [-0.302, -0.151, 0., 0.151, 0.302] {
                racks.plate(
                    case + vec3(x, 0., side * 0.082),
                    vec3(0.064, 0.262, 0.036),
                    Quat::IDENTITY,
                    paint,
                );
            }
        }
        let p = vec3(-1.029, 1.484, side * 1.065);
        racks.armour(p, vec3(1.301, 0.781, 0.482), Quat::IDENTITY, 0.069, paint);
        for x in [-0.474, 0., 0.474] {
            racks.plate(
                p + vec3(x, -0.013, 0.),
                vec3(0.073, 0.793, 0.5),
                Quat::IDENTITY,
                GUNMETAL,
            );
        }
        for x in [-0.24, 0.24] {
            let mut cell = Hull::default();
            cell.collar(p + vec3(x, 0.391, 0.), 0.164, 0.051, DARK);
            cell.collar(p + vec3(x, 0.426, 0.), 0.111, 0.024, light);
            out.add(cell.0.unwrap(), 0, Some(p + vec3(x, 0.438, 0.)), |_| {
                Transform::IDENTITY
            });
        }
        let mut cover = Hull::default();
        let top = p + Vec3::Y * 0.468;
        cover.armour(top, vec3(1.045, 0.064, 0.406), Quat::IDENTITY, 0.018, STEEL);
        cover.plate(
            top + Vec3::Y * 0.036,
            vec3(0.181, 0.024, 0.319),
            Quat::IDENTITY,
            if u.id == "sdf_horizon" { BONE } else { EMBER },
        );
        out.add(
            cover.0.unwrap(),
            0,
            None,
            match (u.id == "vanguard_zenith", side > 0.) {
                (true, true) => shutter::<true>,
                (true, false) => shutter::<false>,
                (false, true) => lid::<true>,
                (false, false) => lid::<false>,
            },
        );
    }
    out.parts.body.merge(&racks.0.unwrap()).unwrap();
}
