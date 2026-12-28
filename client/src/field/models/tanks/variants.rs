//! Fixed mission equipment stays with the lower hull on traverse. Any moving
//! hardware gets its own pivot in hull coordinates or follows the gun cradle.
use super::*;

fn traverse(a: &Action) -> Transform {
    Transform::from_rotation(Quat::from_rotation_y(-a.turret))
}

fn box_rack(h: &mut Hull, p: Vec3, length: f32, paint: u32) {
    h.armour(p, vec3(length, 0.26, 0.487), Quat::IDENTITY, 0.057, paint);
    h.armour(
        p + Vec3::Y * 0.133,
        vec3(length + 0.018, 0.058, 0.49),
        Quat::IDENTITY,
        0.027,
        GUNMETAL,
    );
    for dir in [-1., 1.] {
        h.panel(
            (p + Vec3::X * dir * length * 0.33).into(),
            [0.06, 0.342, 0.503],
            STEEL,
        );
    }
    h.handrail(p + Vec3::Y * 0.151, Quat::IDENTITY, 0.216, DARK);
}

fn plough(out: &mut Outfit, h: &mut Hull, s: f32, paint: u32) {
    let yaw = Quat::from_rotation_y(-s * 0.263);
    let joint = vec3(1.46, 0.69, 0.765 * s);
    let mut boom = Hull::default();
    for dz in [-0.185, 0.185] {
        let p = joint + Vec3::Z * dz;
        h.tube(p, 0.566, 0.131, GUNMETAL);
        boom.limb(p, p + vec3(0.747, -0.265, 0.), 0.12, 0.123, STEEL);
    }
    let centre = vec3(2.226, 0.497, 1.022 * s);
    let blade = yaw * Quat::from_rotation_z(0.182);
    let point = |x, y, z| centre + blade * vec3(x, y, z);
    boom.armour(centre, vec3(0.175, 0.678, 1.458), blade, 0.069, paint);
    boom.plate(
        point(0.082, -0.299, 0.),
        vec3(0.09, 0.101, 1.447),
        blade,
        STEEL,
    );
    for i in -2..=2 {
        let z = i as f32 * 0.285;
        boom.plate(
            point(0.085, 0.033, z),
            vec3(0.051, 0.504, 0.066),
            blade,
            GUNMETAL,
        );
        boom.plate(
            point(0.135, -0.365, z),
            vec3(0.183, 0.151, 0.179),
            blade,
            GUNMETAL,
        );
    }
    out.add(boom.0.unwrap(), 0, None, |a| {
        hinge(
            vec3(1.46, 0.69, 0.),
            Quat::from_rotation_z(0.295 * a.speed.abs() - 0.025 * stroke(a.age, 0.75)),
        )
    });
}

fn optics<const LOW: bool>(a: &Action) -> Transform {
    let x = if LOW { -0.54 } else { -0.355 };
    let sweep = if a.aimed {
        (a.turret - a.yaw).sin()
    } else if LOW {
        (a.time * 1.46).sin() * 0.88
    } else {
        (a.time * 0.91).sin() * 1.38
    };
    traverse(a) * hinge(vec3(x, 0., 0.), Quat::from_rotation_y(sweep))
}

fn sensor(out: &mut Outfit, low: bool, paint: u32, light: u32) {
    let mut scope = Hull::default();
    let p = if low {
        vec3(-0.54, 2.331, 0.)
    } else {
        vec3(-0.355, 2.773, 0.)
    };
    scope.collar(p - Vec3::Y * 0.207, 0.103, 0.312, STEEL);
    scope.collar(p - Vec3::Y * 0.131, 0.162, 0.077, DARK);
    scope.armour(p, vec3(0.388, 0.234, 0.768), Quat::IDENTITY, 0.044, paint);
    scope.panel((p + Vec3::X * 0.19).into(), [0.043, 0.178, 0.662], GLASS);
    for z in [-0.231, 0.231] {
        scope.tube(p + vec3(0.213, 0., z), 0.071, 0.069, light);
    }
    out.add(
        scope.0.unwrap(),
        0,
        None,
        if low { optics::<true> } else { optics::<false> },
    );
}

fn vane<const S: i8>(a: &Action) -> Transform {
    let warm = stroke(a.age, 1.32).max(0.);
    hinge(
        vec3(-0.411, 0.997, 1.15 * S as f32),
        Quat::from_rotation_x(0.87 * S as f32 * warm),
    )
}

fn store<const N: usize>(a: &Action) -> Transform {
    if a.load <= 0. || (a.index % 8 == N && a.age < 0.86) {
        return Transform::from_scale(Vec3::ZERO);
    }
    let (gun, _) = gun_cycle(
        Kind::MissileTank,
        a,
        Kind::MissileTank.tank_muzzle().unwrap(),
    );
    let seat = if a.index % 8 == N {
        (1. - (a.age - 0.86) * 4.).max(0.)
    } else {
        0.
    };
    traverse(a) * gun * Transform::from_xyz(-0.208 * seat, 0., 0.)
}

fn loaded_tubes(out: &mut Outfit, light: u32) {
    for (i, move_round) in [
        store::<0>, store::<1>, store::<2>, store::<3>, store::<4>, store::<5>, store::<6>,
        store::<7>,
    ]
    .into_iter()
    .enumerate()
    {
        let a = Action {
            index: i,
            ..default()
        };
        let (_, tip) = gun_cycle(
            Kind::MissileTank,
            &a,
            Kind::MissileTank.tank_muzzle().unwrap(),
        );
        let mut nose = Hull::default();
        nose.tube(tip - Vec3::X * 0.024, 0.091, 0.082, STEEL);
        nose.tube(tip + Vec3::X * 0.034, 0.033, 0.063, light);
        out.add(nose.0.unwrap(), 0, None, move_round);
    }
}

pub(super) fn fit(out: &mut Outfit, k: Kind, u: &UnitType, paint: u32, light: u32) {
    let mut h = Hull::default();
    let vanguard = u.id.starts_with("vanguard_");
    if vanguard {
        shutters(out, k, paint);
    } else {
        hydraulics(out, k, paint);
    }
    if matches!(
        k,
        Kind::Titan
            | Kind::BastionHunter
            | Kind::BastionSiege
            | Kind::BastionRotary
            | Kind::BastionCommand
    ) {
        deck(&mut h, paint, vanguard);
    }
    for s in [-1., 1.] {
        let tilt = Quat::from_rotation_x(s * 0.26);
        let at = |x, y, z: f32| vec3(x, y, z * s);
        match k {
            Kind::Titan if u.id == "vanguard_fortress_tank" => {
                // Close the gaps between the old four pods with a continuous
                // swept skirt and two rows of sloped ceramic blocks.
                h.armour(
                    at(0., 0.846, 1.721),
                    vec3(3.64, 0.799, 0.274),
                    tilt,
                    0.112,
                    GUNMETAL,
                );
                for i in -2..=2 {
                    let x = i as f32 * 0.693;
                    h.armour(
                        at(x, 0.859, 1.859),
                        vec3(0.66, 0.637, 0.174),
                        tilt,
                        0.064,
                        paint,
                    );
                    h.plate(at(x, 1.111, 1.991), vec3(0.46, 0.064, 0.039), tilt, BONE);
                    h.armour(
                        at(x, 1.295, 1.474),
                        vec3(0.661, 0.253, 0.754),
                        tilt,
                        0.059,
                        paint,
                    );
                }
            }
            Kind::Titan => {
                // Staggered spare shoes on the forward fenders.
                for i in 0..4 {
                    let x = 0.71 + 0.235 * i as f32;
                    h.armour(
                        at(x, 1.315, 1.385),
                        vec3(0.222, 0.106, 0.397),
                        Quat::IDENTITY,
                        0.03,
                        GUNMETAL,
                    );
                    h.panel(at(x, 1.378, 1.385).into(), [0.078, 0.04, 0.397], STEEL);
                }
                h.tube(at(-1.49, 1.347, 1.432), 0.655, 0.123, paint);
                for x in [-1.712, -1.26] {
                    h.tube(at(x, 1.347, 1.432), 0.06, 0.135, DARK);
                }
            }
            Kind::BastionSiege => plough(out, &mut h, s, paint),
            Kind::BastionHunter => {
                h.tube(at(-0.221, 1.307, 1.582), 2.306, 0.153, GUNMETAL);
                h.tube(at(1.172, 1.307, 1.582), 0.578, 0.107, STEEL);
                for x in [-1.24, -0.18, 0.899, 1.48] {
                    h.tube(at(x, 1.307, 1.582), 0.113, 0.169, paint);
                }
                h.armour(
                    at(1.553, 1.305, 1.582),
                    vec3(0.131, 0.361, 0.39),
                    Quat::IDENTITY,
                    0.033,
                    paint,
                );
            }
            Kind::BastionCommand | Kind::HunterCommand => {
                let low = k == Kind::HunterCommand;
                let (y, z) = if low { (1.033, 1.135) } else { (1.376, 1.429) };
                box_rack(
                    &mut h,
                    at(-0.865, y, z),
                    if low { 0.975 } else { 1.354 },
                    paint,
                );
                h.collar(at(-1.284, y + 0.188, z), 0.127, 0.106, STEEL);
                h.collar(at(-1.284, y + 0.268, z), 0.082, 0.084, light);
            }
            Kind::BastionRotary => {
                box_rack(&mut h, at(-0.684, 1.39, 1.493), 1.061, paint);
                h.panel(at(0.718, 1.285, 1.48).into(), [1.35, 0.105, 0.364], DARK);
                for i in 0..9 {
                    let p = at(0.141 + 0.142 * i as f32, 1.368, 1.48);
                    h.collar(p, 0.066, 0.211, 0xcd9756);
                    h.collar(p + Vec3::Y * 0.111, 0.052, 0.049, GUNMETAL);
                }
            }
            Kind::Behemoth => {
                for z in [1.25, 1.56] {
                    let p = at(-1.667, 1.392, z);
                    h.collar(p, 0.178, 0.551, STEEL);
                    h.collar(p + Vec3::Y * 0.24, 0.195, 0.132, DARK);
                    h.collar(p + Vec3::Y * 0.309, 0.15, 0.013, BORE);
                }
            }
            Kind::HunterLaser => {
                h.armour(
                    at(-0.38, 0.932, 1.102),
                    vec3(1.693, 0.173, 0.468),
                    Quat::IDENTITY,
                    0.056,
                    GLASS,
                );
                let mut fins = Hull::default();
                for i in 0..7 {
                    let x = -1.038 + 0.217 * i as f32;
                    h.panel(at(x, 1.022, 1.098).into(), [0.139, 0.034, 0.347], light);
                    fins.plate(at(x, 1.087, 1.088), vec3(0.116, 0.166, 0.519), tilt, STEEL);
                }
                out.add(
                    fins.0.unwrap(),
                    0,
                    None,
                    if s < 0. { vane::<-1> } else { vane::<1> },
                );
            }
            Kind::Hunter => {
                let swept = Quat::from_rotation_y(s * 0.22);
                for x in [-1.231, -0.577, 0.077, 0.731, 1.385] {
                    let center = at(0., 0., 1.02) + swept * at(x, 0.624, 0.384);
                    h.armour(center, vec3(0.621, 0.47, 0.169), swept * tilt, 0.061, paint);
                    h.plate(
                        center + swept * tilt * at(0., 0.126, 0.092),
                        vec3(0.407, 0.051, 0.047),
                        swept * tilt,
                        STEEL,
                    );
                }
            }
            Kind::MissileTank => {
                for z in [1.019, 1.262] {
                    h.tube(at(-0.619, 1.017, z), 1.541, 0.129, STEEL);
                    for x in [-1.229, -0.086] {
                        h.tube(at(x, 1.017, z), 0.135, 0.149, paint);
                    }
                    h.tube(at(0.17, 1.017, z), 0.124, 0.121, DARK);
                }
            }
            _ => unreachable!(),
        }
    }
    match k {
        Kind::MissileTank => loaded_tubes(out, light),
        Kind::HunterCommand => sensor(out, true, paint, light),
        Kind::BastionHunter => sensor(out, false, paint, light),
        _ => {}
    }
    out.parts.body.merge(&h.0.unwrap()).unwrap();
}

/// The main gun traverses independently of the hull. The outer jacket follows
/// that traverse, while the tube can still slide and elevate inside it.
fn recuperator<const SIEGE: bool, const ROTARY: bool, const LARGE: bool>(a: &Action) -> Transform {
    let duration = if SIEGE {
        1.18
    } else if ROTARY {
        0.32
    } else {
        0.79
    };
    let height = if LARGE { 1.92 } else { 2.18 };
    let recoil = stroke(a.age, duration);
    let settle = stroke((a.age - 0.069).max(0.), duration * 0.85);
    let lift = if SIEGE {
        0.095
    } else if ROTARY {
        0.014
    } else {
        0.053
    };
    traverse(a)
        * hinge(
            vec3(0.92, height, 0.),
            Quat::from_rotation_z(a.pitch.clamp(-0.067, 0.24) + lift * recoil),
        )
        * Transform::from_xyz(-0.133 * recoil - 0.049 * settle, 0., 0.)
}

/// Paired hydraulic rods live above the sleeve. The exposed chrome between
/// the stationary seal and the travelling yoke shortens under recoil.
fn hydraulics(out: &mut Outfit, kind: Kind, paint: u32) {
    let large = kind == Kind::Behemoth;
    let y = if large { 1.92 } else { 2.18 };
    let (radius, length) = match kind {
        Kind::BastionSiege => (0.358, 0.307),
        Kind::BastionHunter => (0.187, 0.828),
        Kind::BastionRotary => (0.299, 0.339),
        Kind::Behemoth => (0.279, 0.641),
        _ => (0.19, 0.547),
    };
    let mut rods = Hull::default();
    let heel = if large { 1.231 } else { 1.064 };
    let x = heel + length;
    for s in [-1., 1.] {
        let z = s * radius * 0.665;
        let h = y + radius * 0.96;
        rods.tube(vec3(x - length * 0.5, h, z), length + 0.073, 0.041, STEEL);
        rods.tube(vec3(heel + 0.039, h, z), 0.184, 0.064, DARK);
        rods.tube(vec3(x - 0.05, h, z), 0.116, 0.06, GUNMETAL);
    }
    rods.tube(vec3(x, y, 0.), 0.122, radius, paint);
    rods.tube(vec3(x + 0.066, y, 0.), 0.036, radius * 1.025, STEEL);
    rods.panel(
        [x - 0.015, y + radius * 0.868, 0.],
        [0.144, 0.103, radius * 1.74],
        paint,
    );
    rods.insignia(
        vec3(x - 0.015, y + radius * 0.868 + 0.052, 0.),
        Quat::IDENTITY,
        0.13,
        radius,
        false,
    );
    out.add(
        rods.0.unwrap(),
        0,
        None,
        match kind {
            Kind::BastionSiege => recuperator::<true, false, false>,
            Kind::BastionRotary => recuperator::<false, true, false>,
            Kind::Behemoth => recuperator::<false, false, true>,
            _ => recuperator::<false, false, false>,
        },
    );
}

fn slide<const SIDE: i8, const MISSILES: bool>(a: &Action) -> Transform {
    let active = if MISSILES && (a.index & 1 == 0) != (SIDE < 0) {
        0.
    } else {
        stroke((a.age - 0.036).max(0.), if MISSILES { 0.66 } else { 0.433 })
    };
    let s = SIDE as f32;
    traverse(a) * Transform::from_xyz(-0.203 * active, 0.054 * active, s * 0.122 * active)
}

/// Retracting cheek plates reveal the thermal channel. On the missile
/// carrier only the cowling on the firing bank moves.
fn shutters(out: &mut Outfit, kind: Kind, paint: u32) {
    let missiles = kind == Kind::MissileTank;
    let fortress = kind == Kind::Titan;
    let (x, y, z) = if missiles {
        (-0.26, 1.96, 0.606)
    } else if fortress {
        (-0.226, 2.399, 0.875)
    } else {
        (0.117, 1.64, 0.629)
    };
    let mut frame = Hull::default();
    for s in [-1., 1.] {
        let footprint = |dx: f32, dz: f32| {
            [
                [x + dx, s * (z - 0.23)],
                [x + dx - 0.549, s * (z + 0.175)],
                [x + dx - 1.12, s * (z + dz)],
                [x + dx - 0.359, s * (z - 0.235)],
            ]
        };
        frame.prism(footprint(0.54, 0.223), y - 0.214, y + 0.012, GUNMETAL);
        let yaw = Quat::from_rotation_y(s * 0.447);
        frame.plate(
            vec3(x + 0.144, y + 0.02, s * (z - 0.082)),
            vec3(0.477, 0.026, 0.059),
            yaw,
            GOLD,
        );
        let mut shell = Hull::default();
        shell.prism(footprint(0.582, 0.333), y + 0.012, y + 0.124, paint);
        shell.plate(
            vec3(x + 0.063, y + 0.129, s * (z + 0.002)),
            vec3(0.425, 0.015, 0.077),
            Quat::from_rotation_y(0.555 * s),
            BONE,
        );
        out.add(
            shell.0.unwrap(),
            0,
            None,
            match (s < 0., missiles) {
                (true, true) => slide::<-1, true>,
                (false, true) => slide::<1, true>,
                (true, false) => slide::<-1, false>,
                (false, false) => slide::<1, false>,
            },
        );
    }
    out.parts
        .mount
        .as_mut()
        .unwrap()
        .merge(&frame.0.unwrap())
        .unwrap();
}

/// Leave the four track pods exposed on the SDF carriage. The heavier
/// Vanguard conversion bridges the track wells behind a split glacis.
pub(in crate::field::models) fn deck(h: &mut Hull, paint: u32, vanguard: bool) {
    let rake = Quat::from_rotation_z(-0.364);
    h.insignia(
        vec3(1.418, 1.508, 0.) + rake * Vec3::Y * 0.068,
        rake,
        0.696,
        0.861,
        vanguard,
    );
    for s in [-1., 1.] {
        if vanguard {
            h.prism(
                [
                    [2.415, s * 0.57],
                    [1.512, s * 1.584],
                    [0.24, s * 1.713],
                    [1.263, s * 0.669],
                ],
                1.048,
                1.29,
                GUNMETAL,
            );
            h.prism(
                [
                    [2.415, s * 0.57],
                    [1.462, s * 1.63],
                    [0.83, s * 1.672],
                    [1.473, s * 0.70],
                ],
                1.28,
                1.418,
                paint,
            );
            h.prism(
                [
                    [2.229, s * 0.69],
                    [1.722, s * 1.239],
                    [1.583, s * 1.288],
                    [2.041, s * 0.732],
                ],
                1.419,
                1.432,
                GOLD,
            );
        } else {
            h.armour(
                vec3(1.822, 0.978, s * 1.206),
                vec3(0.379, 0.39, 0.782),
                Quat::IDENTITY,
                0.054,
                paint,
            );
            h.panel([2.016, 0.997, s * 1.206], [0.046, 0.205, 0.61], DARK);
            h.panel([2.045, 1.028, s * 1.206], [0.023, 0.063, 0.486], MINT);
            for z in [0.99, 1.422] {
                h.panel([2.051, 0.886, s * z], [0.067, 0.072, 0.111], STEEL);
            }
        }
    }
}

#[test]
fn missile_shutters_follow_the_active_launch_bank_and_close_on_traverse() {
    let idle = Action {
        turret: 0.7,
        ..default()
    };
    let rest = traverse(&idle);
    for index in 0..8 {
        let shot = Action {
            age: 0.103,
            index,
            ..idle
        };
        let left = slide::<-1, true>(&shot);
        let right = slide::<1, true>(&shot);
        let (open, closed) = if index % 2 == 0 {
            (left, right)
        } else {
            (right, left)
        };
        assert_eq!(closed, rest);
        assert_eq!(open.rotation, rest.rotation);
        assert!(open.translation.length() > 0.2);
        let recovered = Action { age: 1., ..shot };
        assert_eq!(slide::<-1, true>(&recovered), rest);
        assert_eq!(slide::<1, true>(&recovered), rest);
    }
}

#[test]
fn hydraulic_stroke_depends_on_the_weapon_and_returns_to_the_same_elevation() {
    let shot = Action {
        turret: 0.42,
        pitch: 0.12,
        age: 0.51,
        ..default()
    };
    let rest = Action { age: 2., ..shot };
    let siege = recuperator::<true, false, false>;
    let rotary = recuperator::<false, true, false>;
    assert_eq!(rotary(&shot), rotary(&rest));
    assert_ne!(siege(&shot), siege(&rest));
    assert_eq!(rotary(&rest), siege(&rest));
    let bearing = traverse(&shot).rotation * Quat::from_rotation_z(shot.pitch);
    assert!(siege(&rest).rotation.abs_diff_eq(bearing, 0.0001));
}
