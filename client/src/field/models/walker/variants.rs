use super::*;

fn rifle<const N: usize>(a: &Action) -> Transform {
    let arm = if N < 2 {
        shoulder::<-1>(a)
    } else {
        shoulder::<1>(a)
    };
    let recoil = if a.index == N {
        stroke(a.age, 0.357)
    } else {
        0.
    };
    arm * Transform::from_xyz(-0.271 * recoil, 0., 0.)
}

pub(super) fn rifle_motion(s: f32, i: usize) -> fn(&Action) -> Transform {
    [rifle::<0>, rifle::<1>, rifle::<2>, rifle::<3>, rifle::<4>][if s < 0. { i } else { i + 2 }]
}

pub(super) fn nozzle<const N: usize>(a: &Action) -> Transform {
    let recoil = if a.index == N {
        stroke(a.age, 0.601)
    } else {
        0.
    };
    shoulder::<1>(a) * Transform::from_xyz(-0.163 * recoil, 0., 0.)
}

pub(super) fn chassis(u: &UnitType, paint: u32, light: u32) -> (Mesh, [[Mesh; PIECES]; 2]) {
    let (mut body, mut legs) = geometry(paint, u.id.starts_with("vanguard_"));
    let mut h = Hull::default();
    for (side, leg) in SIDES.into_iter().zip(&mut legs) {
        let at = |x, y, z: f32| vec3(x, y, z * side);
        let mut shin = Hull::default();
        let pitch = Quat::from_rotation_z(0.217);
        match u.id.as_str() {
            "sdf_scout_walker" => {
                let p = at(-0.38, 3.134, 1.329);
                h.armour(
                    p,
                    vec3(0.549, 0.228, 0.475),
                    Quat::IDENTITY,
                    0.048,
                    GUNMETAL,
                );
                h.limb(p, p + at(-0.485, 0.952, 0.149), 0.036, 0.036, STEEL);
                h.collar(p + at(-0.485, 0.952, 0.149), 0.045, 0.121, light);
                shin.pin(at(0., 0.468, 0.238), 0.116, 0.095, STEEL);
                shin.pin(at(0., 0.468, 0.291), 0.091, 0.041, GLASS);
            }
            "vanguard_exo_armor_kinetic" => {
                // Box magazines sit behind the two rifle cradles.
                let p = at(-0.876, 2.68, 1.332);
                h.armour(p, vec3(0.577, 1.151, 0.761), pitch, 0.071, GUNMETAL);
                h.armour(
                    p + at(-0.046, 0.455, 0.),
                    vec3(0.614, 0.227, 0.79),
                    pitch,
                    0.056,
                    paint,
                );
                for i in -2..=2 {
                    h.pin(
                        p + at(-0.032 * i as f32, 0.155 * i as f32, 0.371),
                        0.068,
                        0.104,
                        0xd9a258,
                    );
                }
                shin.armour(
                    at(0.18, 0.545, 0.236),
                    vec3(0.304, 0.525, 0.178),
                    pitch,
                    0.042,
                    GUNMETAL,
                );
            }
            "vanguard_exo_armor_shock" => {
                let turn = Quat::from_rotation_x(side * 0.306);
                h.armour(
                    at(-0.077, 3.147, 1.385),
                    vec3(1.289, 0.412, 1.156),
                    turn,
                    0.116,
                    paint,
                );
                for x in [-0.395, 0., 0.395] {
                    h.plate(at(x, 3.353, 1.439), vec3(0.148, 0.042, 0.876), turn, BONE);
                }
                let p = at(0.781, 2.396, 0.502);
                h.armour(p, vec3(0.352, 0.392, 0.488), pitch, 0.093, paint);
                shin.armour(
                    at(0.238, 0.56, 0.),
                    vec3(0.232, 0.819, 0.671),
                    pitch,
                    0.073,
                    paint,
                );
                shin.plate(at(0.348, 0.567, 0.), vec3(0.071, 0.142, 0.559), pitch, BONE);
            }
            "vanguard_iron_walker_fusion" => {
                let base = at(-0.847, 3., 0.718);
                h.armour(base, vec3(0.662, 1.167, 0.421), pitch, 0.068, DARK);
                for i in 0..6 {
                    let p = base + pitch * vec3(0., 0.177 * i as f32 - 0.316, 0.);
                    h.plate(p, vec3(0.679, 0.101, 0.455), pitch, STEEL);
                    h.plate(p + Vec3::Y * 0.066, vec3(0.694, 0.045, 0.421), pitch, light);
                }
                h.limb(base, at(-0.616, 2.579, 1.251), 0.189, 0.169, paint);
                shin.limb(
                    at(0., 0.717, 0.195),
                    at(-0.172, 0.22, 0.176),
                    0.134,
                    0.106,
                    STEEL,
                );
            }
            _ => {
                let p = at(-0.952, 2.711, 1.378);
                h.pin(p, 0.513, 0.814, paint);
                for offset in [-0.374, 0.387] {
                    h.pin(p + at(0., 0., offset), 0.532, 0.087, STEEL);
                }
                h.pin(p + at(0., 0., 0.443), 0.39, 0.099, GUNMETAL);
                h.pin(p + at(0., 0., 0.502), 0.18, 0.052, BONE);
                for i in 0..7 {
                    let (s, c) = (0.45 * i as f32).sin_cos();
                    h.pin(
                        p + at(-0.423 * c, 0.463 * s - 0.094, 0.516),
                        0.067,
                        0.049,
                        0xca9855,
                    );
                }
                shin.armour(
                    at(-0.095, 0.495, 0.212),
                    vec3(0.307, 0.527, 0.175),
                    pitch,
                    0.055,
                    paint,
                );
            }
        }
        leg[1].merge(&shin.0.unwrap()).unwrap();
    }
    body.merge(&h.0.unwrap()).unwrap();
    (body, legs)
}

pub(super) fn hardware(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    if u.id == "sdf_scout_walker" {
        let mut scope = Hull::default();
        let p = vec3(0.114, 3.799, 0.037);
        scope.collar(p - Vec3::Y * 0.309, 0.096, 0.562, STEEL);
        scope.collar(p - Vec3::Y * 0.151, 0.176, 0.108, DARK);
        scope.armour(p, vec3(0.419, 0.279, 0.867), Quat::IDENTITY, 0.047, paint);
        scope.panel((p + Vec3::X * 0.214).into(), [0.032, 0.183, 0.716], GLASS);
        for z in [-0.218, 0.218] {
            scope.tube(p + vec3(0.242, 0., z), 0.048, 0.076, light);
        }
        out.add(scope.0.unwrap(), 0, None, |a| {
            hinge(
                vec3(0.114, 3.799, 0.037),
                Quat::from_rotation_y(if a.aimed {
                    -a.yaw
                } else {
                    1.13 * (a.time * 2.17).sin()
                }),
            )
        });
    }
    if u.id == "vanguard_iron_walker_fusion" {
        let mut cap = Hull::default();
        for s in SIDES {
            let p = vec3(-0.979, 3.535, 0.718 * s);
            cap.armour(
                p,
                vec3(0.733, 0.18, 0.549),
                Quat::from_rotation_z(0.217),
                0.053,
                paint,
            );
            cap.collar(p - Vec3::Y * 0.23, 0.106, 0.53, light);
        }
        out.add(cap.0.unwrap(), 0, None, |a| {
            Transform::from_xyz(0., 0.347 * stroke(a.age, 1.217), 0.)
        });
    }
}
