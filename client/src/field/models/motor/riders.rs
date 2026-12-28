//! Rider joints in the bike's saddle space. Both boots stay on the pegs.
use super::*;

fn cut(a: &Action) -> f32 {
    let t = (a.age / 0.41).clamp(0., 1.);
    if t == 1. {
        0.
    } else {
        (std::f32::consts::PI * t.sqrt()).sin().powi(2)
    }
}

fn seat(a: &Action) -> Transform {
    let tuck = 0.102 * a.speed.abs() + 0.012 * (a.time * 2.8).sin();
    pivot(
        vec3(-0.368, 0.979, 0.),
        Quat::from_rotation_x(a.bank * 0.49) * Quat::from_rotation_z(-tuck),
    )
}

fn head(a: &Action) -> Transform {
    let look = if a.aimed {
        -a.yaw.clamp(-0.66, 0.66)
    } else {
        0.21 * (a.time * 1.2).sin() * (1. - a.speed.abs())
    };
    seat(a)
        * pivot(
            vec3(0.124, 1.477, 0.),
            Quat::from_rotation_y(look - a.bank * 1.3)
                * Quat::from_rotation_x(-a.bank)
                * Quat::from_rotation_z(0.118 * a.speed.abs()),
        )
}

fn arm<const RIGHT: bool>(a: &Action) -> Transform {
    let grip = vec3(0.435, 1.125, if RIGHT { 0.396 } else { -0.396 });
    pivot(
        grip,
        Quat::from_rotation_x(0.22 * a.bank) * Quat::from_rotation_z(-0.04 * a.speed.abs()),
    )
}

fn swing(a: &Action) -> Transform {
    let reach = cut(a);
    arm::<true>(a)
        * pivot(
            vec3(-0.052, 1.362, 0.256),
            Quat::from_rotation_y(-0.74 * reach) * Quat::from_rotation_z(0.42 * reach),
        )
}

pub(super) fn dress(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    let assault = u.assault_bike();
    let [jacket, head_mesh, left, right] = Hull::bike_rider(paint, light);
    out.add(jacket, 0, None, seat);
    out.add(head_mesh, 0, None, head);
    out.add(left, 0, None, arm::<false>);
    let (gun, tip) = carbine(
        vec3(0.826, 1.056, -0.349),
        if assault { 0.426 } else { 0.773 },
        paint,
    );
    out.add(gun, 0, Some(tip), |a| {
        Transform::from_xyz(-0.052 * a.kick, 0., 0.)
    });
    let mut pack = Hull::default();
    pack.prism(
        [
            [0.827, -0.269],
            [1.119, -0.212],
            [1.363, 0.],
            [1.119, 0.212],
            [0.827, 0.269],
        ],
        1.113,
        1.241,
        paint,
    );
    pack.insignia(vec3(1.105, 1.241, 0.), Quat::IDENTITY, 0.394, 0.391, true);
    for s in [-1., 1.] {
        pack.prism(
            [
                [-1.549, 0.522 * s],
                [-1.059, 0.153 * s],
                [-0.634, 0.132 * s],
                [-0.879, 0.423 * s],
            ],
            0.874,
            1.008,
            paint,
        );
        pack.plate(
            vec3(-1.284, 1.01, 0.412 * s),
            vec3(0.274, 0.027, 0.057),
            Quat::from_rotation_y(0.301 * s),
            GOLD,
        );
    }
    if assault {
        let grip = vec3(0.497, 1.152, 0.493);
        let mut saw = Hull::default();
        saw.saw(grip, -0.201, paint, light);
        out.add(
            saw.0.unwrap(),
            1,
            Some(grip + vec3(0.713, -0.145, 0.)),
            |a| {
                swing(a)
                    * pivot(
                        vec3(0.497, 1.152, 0.493),
                        Quat::from_rotation_y(-0.59 * cut(a)),
                    )
            },
        );
        out.add(right, 1, None, swing);
        let rack = vec3(-0.933, 1.113, 0.375);
        pack.collar(rack, 0.144, 0.136, DARK);
        for side in [-1., 1.] {
            pack.armour(
                vec3(0.181, 0.785, side * 0.418),
                vec3(0.393, 0.317, 0.113),
                Quat::from_rotation_z(-0.38),
                0.051,
                paint,
            );
            pack.plate(
                vec3(0.171, 0.798, side * 0.476),
                vec3(0.206, 0.046, 0.024),
                Quat::from_rotation_z(-0.38),
                BONE,
            );
        }
        let mut bomb = Hull::default();
        bomb.collar(rack + Vec3::Y * 0.097, 0.126, 0.106, STEEL);
        bomb.collar(rack + Vec3::Y * 0.15, 0.096, 0.044, EMBER);
        bomb.panel([-0.933, 1.289, 0.375], [0.132, 0.024, 0.045], DARK);
        out.add(bomb.0.unwrap(), 2, Some(rack + Vec3::Y * 0.17), |a| {
            if a.load <= 0. {
                Transform::from_scale(Vec3::ZERO)
            } else {
                Transform::IDENTITY
            }
        });
    } else {
        out.add(right, 0, None, arm::<true>);
        // A stabilised optical head and stowed rangefinder above the pack.
        pack.armour(
            vec3(-1.042, 1.158, 0.),
            vec3(0.373, 0.17, 0.716),
            Quat::IDENTITY,
            0.049,
            paint,
        );
        let mut scope = Hull::default();
        let mast = vec3(-1.101, 1.214, 0.);
        scope.collar(mast, 0.109, 0.193, DARK);
        scope.limb(mast, mast + vec3(-0.18, 0.667, 0.), 0.038, 0.038, STEEL);
        scope.collar(mast + vec3(-0.18, 0.667, 0.), 0.046, 0.088, light);
        out.add(scope.0.unwrap(), 0, None, |a| {
            pivot(
                vec3(-1.101, 1.214, 0.),
                Quat::from_rotation_z(0.214 * a.speed.abs() + 0.025 * (a.time * 14.).sin()),
            )
        });
        let mut sensor = Hull::default();
        sensor.armour(
            vec3(-1.042, 1.329, 0.198),
            vec3(0.246, 0.176, 0.226),
            Quat::IDENTITY,
            0.04,
            GUNMETAL,
        );
        sensor.tube(vec3(-0.913, 1.329, 0.198), 0.066, 0.064, GLASS);
        sensor.tube(vec3(-0.875, 1.329, 0.198), 0.019, 0.034, light);
        out.add(sensor.0.unwrap(), 0, None, |a| {
            pivot(
                vec3(-1.042, 1.329, 0.198),
                Quat::from_rotation_y(-0.89 + 0.63 * (a.time * 1.48).sin()),
            )
        });
    }
    out.add(pack.0.unwrap(), 0, None, |_| Transform::IDENTITY);
}
