//! Bodywork in chassis space, in metres before the tactical scale is applied.
//! The axle and track positions are shared with transport and tracks.
use super::*;

pub(super) fn vehicle(h: &mut Hull, kind: Kind, paint: u32, vanguard: bool, command: bool) {
    let tracked = matches!(kind, Kind::Carrier | Kind::TrackedAA);
    let rear = if tracked { -1.74 } else { -1.597 };
    let half = if tracked { 0.918 } else { 0.809 };
    let nose = if tracked { 1.79 } else { 1.54 };
    let middle = (rear + nose) * 0.5;
    let length = nose - rear;
    h.armour(
        vec3(middle, 0.567, 0.),
        vec3(length, 0.513, half * 1.84),
        Quat::IDENTITY,
        0.112,
        DARK,
    );
    h.armour(
        vec3(-0.124, 0.914, 0.),
        vec3(2.863, 0.514, half * 2.),
        Quat::IDENTITY,
        0.076,
        paint,
    );
    h.panel(
        [rear + 0.109, 0.936, 0.],
        [0.326, 0.846, half * 1.82],
        GUNMETAL,
    );
    if !tracked {
        for side in [-1., 1.] {
            for x in [-1.09, -0.1, 1.02] {
                h.road_wheel(x, side * 1.07, 0.415, paint);
                let hub = vec3(x, 0.415, side * 1.154);
                h.add(
                    Cylinder::new(0.123, 0.041)
                        .mesh()
                        .resolution(if vanguard { 6 } else { 12 })
                        .build(),
                    Transform::from_translation(hub)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    GUNMETAL,
                );
                h.add(
                    Cylinder::new(0.089, 0.032)
                        .mesh()
                        .resolution(if vanguard { 6 } else { 12 })
                        .build(),
                    Transform::from_translation(hub + Vec3::Z * side * 0.027)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    paint,
                );
            }
            h.panel([-1.526, 0.597, 0.945 * side], [0.091, 0.576, 0.374], DARK);
            h.panel(
                [-1.584, 0.727, 0.945 * side],
                [0.073, 0.119, 0.279],
                0xce4332,
            );
        }
    } else {
        // Upper rail and access pads leave the moving shoes exposed.
        for side in [-1., 1.] {
            h.panel([0., 0.941, side * 1.109], [3.692, 0.173, 0.633], STEEL);
            for n in 0..6 {
                let x = n as f32 * 0.586 - 1.455;
                h.armour(
                    vec3(x, 0.865, side * 1.424),
                    vec3(0.531, 0.137, 0.211),
                    Quat::from_rotation_x(FRAC_PI_2),
                    0.04,
                    paint,
                );
                h.tube(vec3(x, 0.962, side * 1.478), 0.147, 0.035, STEEL);
            }
            h.panel([-1.807, 0.928, side * 1.12], [0.131, 0.221, 0.527], DARK);
            h.panel(
                [-1.881, 0.982, side * 1.12],
                [0.042, 0.074, 0.374],
                0xca482d,
            );
            h.panel([-0.463, 1.053, side * 1.187], [2.56, 0.072, 0.433], paint);
        }
    }
    if vanguard {
        spear(h, tracked, paint);
    } else {
        slab(h, tracked, paint);
    }
    if command {
        h.service_rack(paint);
        h.armour(
            vec3(-0.82, 1.82, 0.),
            vec3(1.536, 0.547, 1.655),
            Quat::IDENTITY,
            0.071,
            GUNMETAL,
        );
        for side in [-1., 1.] {
            h.armour(
                vec3(-0.817, 2.107, 0.551 * side),
                vec3(1.486, 0.13, 0.436),
                Quat::IDENTITY,
                0.041,
                paint,
            );
            h.panel([-0.802, 2.178, 0.547 * side], [0.817, 0.045, 0.153], MINT);
        }
    }
}

fn slab(h: &mut Hull, tracks: bool, paint: u32) {
    let end = if tracks { 1.978 } else { 1.796 };
    let edge = if tracks { 1.442 } else { 1.183 };
    let half = if tracks { 0.969 } else { 0.859 };
    let nose = end - 0.122;
    // A full-width bumper, recessed grille and continuous visor define the bow.
    h.armour(
        vec3(end - 0.312, 0.835, 0.),
        vec3(0.529, 0.569, 1.978 * half),
        Quat::IDENTITY,
        0.073,
        paint,
    );
    h.armour(
        vec3(end - 0.053, 0.672, 0.),
        vec3(0.165, 0.208, 2.16 * half),
        Quat::IDENTITY,
        0.052,
        GUNMETAL,
    );
    h.panel([end - 0.026, 0.899, 0.], [0.067, 0.218, 1.311], DARK);
    for i in -4..=4 {
        h.panel(
            [end + 0.016, 0.899, i as f32 * 0.139],
            [0.036, 0.189, 0.051],
            STEEL,
        );
    }
    h.towing_eyes(end - 0.207, 0.501);
    h.armour(
        vec3(0.101, 1.197, 0.),
        vec3((nose - 0.101) * 2., 0.34, half * 1.953),
        Quat::IDENTITY,
        0.053,
        GLASS,
    );
    h.panel([nose + 0.009, 1.208, 0.], [0.07, 0.187, half * 1.847], DARK);
    h.panel(
        [nose + 0.051, 1.227, 0.],
        [0.039, 0.063, half * 1.697],
        MINT,
    );
    h.armour(
        vec3((nose - 0.253) * 0.5, 1.41, 0.),
        vec3(nose + 0.347, 0.223, half * 2.155),
        Quat::IDENTITY,
        0.075,
        paint,
    );
    h.insignia(
        vec3((nose + 0.449) * 0.5, 1.523, 0.),
        Quat::IDENTITY,
        nose - 0.449,
        0.719,
        false,
    );
    for s in [-1., 1.] {
        // Three individual shoulder boxes carry the flat upper line to the rear.
        for (i, x) in [-1.13, -0.102, 0.992].into_iter().enumerate() {
            let len = if i == 2 { 1.133 } else { 0.982 };
            let p = vec3(x, 1.002, edge * s);
            h.armour(
                p - Vec3::Z * 0.228 * s,
                vec3(len, 0.263, 0.501),
                Quat::IDENTITY,
                0.049,
                paint,
            );
            h.plate(
                p + Vec3::Z * 0.025 * s,
                vec3(len * 0.649, 0.114, 0.042),
                Quat::IDENTITY,
                GUNMETAL,
            );
            h.plate(
                p + Vec3::Z * 0.048 * s,
                vec3(len * 0.477, 0.043, 0.017),
                Quat::IDENTITY,
                STEEL,
            );
        }
        let light = vec3(end - 0.087, 1.015, (edge - 0.19) * s);
        h.armour(
            light - Vec3::X * 0.087,
            vec3(0.45, 0.359, 0.456),
            Quat::IDENTITY,
            0.055,
            paint,
        );
        h.plate(
            light + Vec3::X * 0.139,
            vec3(0.051, 0.189, 0.317),
            Quat::IDENTITY,
            GUNMETAL,
        );
        h.plate(
            light + Vec3::X * 0.169,
            vec3(0.019, 0.112, 0.221),
            Quat::IDENTITY,
            BONE,
        );
        for x in [0.09, 0.74, 1.317] {
            h.panel([x, 1.209, (half - 0.016) * s], [0.078, 0.266, 0.102], paint);
        }
        // Two rear deck boxes and a strip of raised armour over the track.
        let rear = vec3(-0.997, 1.289, (half * 0.537) * s);
        h.armour(
            rear,
            vec3(1.311, 0.472, half * 1.021),
            Quat::IDENTITY,
            0.066,
            GUNMETAL,
        );
        h.armour(
            rear + Vec3::Y * 0.207,
            vec3(1.297, 0.156, half),
            Quat::IDENTITY,
            0.047,
            paint,
        );
        h.panel([-0.989, 1.576, 0.218 * s], [1.159, 0.019, 0.148], BONE);
        h.panel(
            [-1.045, 1.283, (half + 0.046) * s],
            [0.927, 0.159, 0.092],
            paint,
        );
        h.panel(
            [-1.05, 1.307, (half + 0.096) * s],
            [0.542, 0.073, 0.017],
            STEEL,
        );
        if tracks {
            h.handrail(
                vec3(-0.717, 1.578, 0.733 * s),
                Quat::IDENTITY,
                0.219,
                GUNMETAL,
            );
            h.panel([1.049, 1.225, s * 1.183], [0.879, 0.079, 0.319], STEEL);
        }
    }
}

fn spear(h: &mut Hull, tracks: bool, paint: u32) {
    let reach = if tracks { 2.474 } else { 2.216 };
    let edge = if tracks { 1.547 } else { 1.252 };
    let crown = if tracks { 1.711 } else { 1.473 };
    let half = if tracks { 0.991 } else { 0.895 };
    h.towing_eyes(1.246, 0.471);
    // The centre stops well behind the outer tips, leaving a true fork
    // through every armour layer instead of a dark notch painted on top.
    h.prism(
        [
            [-1.619, -0.741],
            [0.681, -0.806],
            [crown, 0.],
            [0.681, 0.806],
            [-1.619, 0.741],
        ],
        0.931,
        1.426,
        GLASS,
    );
    h.prism(
        [
            [-1.65, -0.721],
            [0.577, -half],
            [crown, 0.],
            [0.577, half],
            [-1.65, 0.721],
        ],
        1.357,
        1.528,
        paint,
    );
    h.insignia(
        vec3(crown - 0.566, 1.529, 0.),
        Quat::IDENTITY,
        0.763,
        1.102,
        true,
    );
    for s in [-1., 1.] {
        // A swept spine above the passing plates shields each row of wheels.
        h.prism(
            [
                [-1.736, 0.613 * s],
                [-1.392, 1.067 * s],
                [0.841, 1.037 * s],
                [1.247, 0.611 * s],
            ],
            0.904,
            1.249,
            GUNMETAL,
        );
        for i in 0..3 {
            let x = -1.639 + i as f32 * 0.939;
            h.prism(
                [
                    [x - 0.144, edge * s],
                    [x + 0.299, (edge - 0.377) * s],
                    [x + 1.144, (edge - 0.401) * s],
                    [x + 0.684, edge * s],
                ],
                0.871,
                1.003,
                paint,
            );
            h.prism(
                [
                    [x + 0.137, (edge - 0.056) * s],
                    [x + 0.421, (edge - 0.29) * s],
                    [x + 0.713, (edge - 0.29) * s],
                    [x + 0.452, (edge - 0.056) * s],
                ],
                1.004,
                1.019,
                DARK,
            );
        }
        let p = vec3(-0.783, 1.423, 0.805 * s);
        h.prism(
            [
                [-1.914, (edge - 0.098) * s],
                [-1.203, 0.342 * s],
                [0.272, 0.508 * s],
                [0.501, 0.844 * s],
                [-0.117, (edge - 0.105) * s],
            ],
            1.307,
            1.491,
            paint,
        );
        for i in -2..=2 {
            h.plate(
                p + vec3(i as f32 * 0.159, 0.077, 0.),
                vec3(0.075, 0.024, 0.429),
                Quat::from_rotation_y(-s * 0.546),
                GUNMETAL,
            );
        }
        // Broad roots narrow into two isolated projecting tips.
        h.prism(
            [
                [0.226, (edge - 0.026) * s],
                [0.84, 0.354 * s],
                [reach, 0.824 * s],
                [reach - 0.797, (edge + 0.018) * s],
            ],
            0.63,
            0.91,
            DARK,
        );
        h.prism(
            [
                [0.254, (edge - 0.032) * s],
                [0.829, 0.348 * s],
                [reach, 0.824 * s],
                [reach - 0.769, (edge + 0.018) * s],
            ],
            0.901,
            1.065,
            paint,
        );
        h.prism(
            [
                [1.279, (edge - 0.088) * s],
                [reach - 0.54, 0.79 * s],
                [reach - 0.118, 0.839 * s],
            ],
            1.066,
            1.081,
            GOLD,
        );
        let a = vec3(0.827, 1.236, 0.621 * s);
        h.limb(a, vec3(crown - 0.07, 1.236, 0.067 * s), 0.052, 0.044, GOLD);
        h.panel([-1.426, 1.458, 0.422 * s], [0.279, 0.155, 0.252], GUNMETAL);
    }
}

/// The self-propelled gun rides on the carrier platform. The towable mounts
/// keep their axle clear and carry the frontal shield on the draw frame.
pub(in super::super) fn gun_carrier(h: &mut Hull, kind: Kind, paint: u32, vanguard: bool) {
    if kind == Kind::TrackedAA {
        vehicle(h, kind, paint, vanguard, false);
        return;
    }
    if vanguard {
        h.prism(
            [
                [0.45, -0.535],
                [0.767, -0.556],
                [1.098, 0.],
                [0.767, 0.556],
                [0.45, 0.535],
            ],
            0.533,
            0.779,
            paint,
        );
        for s in [-1., 1.] {
            h.prism(
                [
                    [0.564, 1.037 * s],
                    [0.521, 0.465 * s],
                    [0.964, 0.382 * s],
                    [1.523, 0.615 * s],
                    [0.765, 1.071 * s],
                ],
                0.357,
                0.722,
                paint,
            );
            h.prism(
                [[0.773, 1.078 * s], [0.922, 0.631 * s], [1.534, 0.62 * s]],
                0.653,
                0.779,
                GUNMETAL,
            );
            h.plate(
                vec3(1.203, 0.782, 0.758 * s),
                vec3(0.41, 0.031, 0.067),
                Quat::from_rotation_y(0.536 * s),
                GOLD,
            );
        }
        h.insignia(vec3(0.808, 0.779, 0.), Quat::IDENTITY, 0.437, 0.785, true);
    } else {
        h.armour(
            vec3(0.842, 0.566, 0.),
            vec3(0.609, 0.402, 1.825),
            Quat::IDENTITY,
            0.061,
            paint,
        );
        for s in [-1., 1.] {
            h.panel([1.143, 0.589, 0.571 * s], [0.069, 0.211, 0.526], DARK);
            h.panel([1.186, 0.618, 0.571 * s], [0.036, 0.072, 0.414], MINT);
        }
        h.insignia(vec3(0.854, 0.767, 0.), Quat::IDENTITY, 0.445, 0.858, false);
    }
}
