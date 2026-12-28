//! Utility aircraft have side-by-side flight decks, armoured Ravens and
//! Falcons sit their crew in tandem. All retain the same tail fan axis.
use super::*;

pub(super) fn rotors(u: &UnitType) -> usize {
    match u.id.as_str() {
        "support_heli_heavy" => 6,
        "support_heli_small" | "vanguard_kestrel" | "sdf_command_lift" => 3,
        "support_heli"
        | "sdf_grav_lander"
        | "vanguard_raven_dropship"
        | "vanguard_raven_hunter"
        | "vanguard_raven_aa" => 5,
        _ => 4,
    }
}

pub(super) fn profile(hull: &mut Hull, u: &UnitType, paint: u32, light: u32, vanguard: bool) {
    let command = u.commander;
    let cargo = u.supply_capacity > 0;
    let width = match u.id.as_str() {
        "support_heli_heavy" => 0.79,
        "support_heli" => 0.641,
        "support_heli_small" => 0.459,
        "vanguard_kestrel" => 0.517,
        "sdf_grav_lander" => 0.619,
        "sdf_command_lift" => 0.544,
        "vanguard_command_lift" => 0.468,
        _ => 0.402,
    };
    if command || mission::has_cabin(u) {
        let nose = match u.id.as_str() {
            "support_heli_heavy" => 2.038,
            "support_heli" => 1.847,
            "vanguard_kestrel" => 1.967,
            "sdf_grav_lander" => 1.789,
            "vanguard_command_lift" => 1.928,
            _ => 1.747,
        } + if cargo && vanguard { 0.247 } else { 0. };
        let roof = if cargo && vanguard {
            1.367
        } else if cargo {
            1.562
        } else if vanguard {
            1.281
        } else {
            1.418
        };
        let edge = if vanguard { 0.882 } else { 1.088 };
        if vanguard {
            hull.prism(
                [
                    [0.196, -0.575 * width],
                    [edge - 0.02, -0.497 * width],
                    [edge + 0.203, 0.],
                    [edge - 0.02, 0.497 * width],
                    [0.196, 0.575 * width],
                ],
                roof - 0.082,
                roof + 0.029,
                paint,
            );
            hull.insignia(
                vec3(0.578, roof + 0.029, 0.),
                Quat::IDENTITY,
                0.442,
                0.901 * width,
                true,
            );
        } else {
            hull.armour(
                vec3(0.691, roof - 0.023, 0.),
                vec3(0.83, 0.132, 1.257 * width),
                Quat::IDENTITY,
                0.042,
                paint,
            );
            hull.insignia(
                vec3(0.691, roof + 0.043, 0.),
                Quat::IDENTITY,
                0.657,
                width,
                false,
            );
        }
        // Lower side rails turn up into the jaw below the windscreen.
        loft(
            hull,
            [-0.87, 0.496, 1.166, width * 0.71],
            |p| p,
            [
                ([0.16, 0.31, 1.131, width * 0.956], GUNMETAL),
                ([0.732, 0.32, 1.166, width], paint),
                ([nose - 0.32, 0.47, 0.888, width * 0.783], paint),
                ([nose, 0.622, 0.792, width * 0.519], GUNMETAL),
            ]
            .into_iter(),
        );
        skin(
            hull,
            &[
                [0.153, 1.008, roof - 0.075, width * 0.81],
                [0.441, 0.824, roof, width * 1.027],
                [edge, 0.793, roof - 0.052, width * 0.95],
                [nose - 0.072, 0.733, 0.855, width * 0.55],
            ],
            |p| p,
            GLASS,
        );
        skin(
            hull,
            &[
                [0.189, roof - 0.139, roof + 0.021, width * 0.845],
                [edge + 0.036, roof - 0.091, roof - 0.019, width * 0.763],
            ],
            |p| p,
            paint,
        );
        hull.limb(
            vec3(edge, roof - 0.043, 0.),
            vec3(nose - 0.081, 0.851, 0.),
            0.05,
            0.061,
            GUNMETAL,
        );
        hull.panel([nose, 0.72, 0.], [0.075, 0.044, width * 0.647], light);
        for side in [-1., 1.] {
            hull.limb(
                vec3(edge, roof - 0.098, side * width * 0.83),
                vec3(edge + 0.05, 0.814, side * width * 0.872),
                0.074,
                0.088,
                STEEL,
            );
            hull.limb(
                vec3(0.457, 0.89, side * width),
                vec3(edge, 0.858, side * width * 0.954),
                0.049,
                0.063,
                DARK,
            );
            hull.plate(
                vec3(0.884, 0.621, side * width * 0.96),
                vec3(0.66, 0.128, 0.116),
                Quat::from_rotation_y(side * 0.165),
                paint,
            );
            for i in 0..3 {
                hull.panel(
                    [
                        0.725 + i as f32 * 0.105,
                        0.615,
                        side * (width + 0.04 - i as f32 * 0.013),
                    ],
                    [0.035, 0.081, 0.046],
                    GUNMETAL,
                );
            }
            if cargo {
                if width > 0.7 {
                    // High-capacity freighters carry their cargo well outboard.
                    // Two short vertical fins steady the longer panniers.
                    if !vanguard {
                        striped(
                            hull,
                            [0., -2.487, -2.003, 0.069],
                            [0.575, -2.604, -2.334, 0.026],
                            |p| vec3(p.y, 1.096 + p.x, side * (0.634 + 0.21 * p.x) - p.z),
                            &[(0.54, paint), (0.73, BONE), (1., GUNMETAL)],
                        );
                    }
                    hull.armour(
                        vec3(0.016, 0.089, 0.79 * side),
                        vec3(1.91, 0.16, 0.207),
                        Quat::IDENTITY,
                        0.053,
                        GUNMETAL,
                    );
                    for x in [-0.692, 0.62] {
                        hull.panel([x, 0.102, 0.788 * side], [0.139, 0.164, 0.226], STEEL);
                        hull.limb(
                            vec3(x, 0.149, 0.791 * side),
                            vec3(x, 0.425, 0.89 * side),
                            0.119,
                            0.126,
                            paint,
                        );
                    }
                }
                // Sturdy outriggers keep the cabin floor above its pallet
                // rails. Heavy lifts have full-length engine shoulders.
                let z = width * 1.051 * side;
                let x = if width > 0.7 { -2.059 } else { -1.743 };
                skin(
                    hull,
                    &[
                        [x, 0.849, 1.049, 0.062],
                        [-0.925, 0.793, 1.347, 0.198],
                        [0.083, 0.861, 1.305, 0.188],
                        [0.274, 0.963, 1.203, 0.105],
                    ],
                    |p| p + Vec3::Z * z,
                    paint,
                );
                hull.tube(vec3(0.279, 1.078, z), 0.058, 0.108, DARK);
                vanes(hull, vec3(0.312, 1.078, z), 0.079);
                for i in 0..4 {
                    hull.plate(
                        vec3(-0.802 + i as f32 * 0.126, 1.329, z),
                        vec3(0.06, 0.067, 0.218),
                        Quat::from_rotation_z(0.21),
                        STEEL,
                    );
                }
            }
        }
    } else if vanguard {
        // A low fighter-style hood, a dorsal spine and offset shoulders.
        skin(
            hull,
            &[
                [0.137, 1.014, 1.359, 0.278],
                [0.563, 0.933, 1.552, 0.455],
                [1.057, 0.845, 1.351, 0.387],
                [1.681, 0.692, 0.818, 0.221],
            ],
            |v| v,
            GLASS,
        );
        skin(
            hull,
            &[[0.504, 0.947, 1.557, 0.467], [0.569, 0.934, 1.572, 0.474]],
            |v| v,
            paint,
        );
        hull.limb(
            vec3(1.055, 1.356, 0.),
            vec3(1.681, 0.821, 0.),
            0.048,
            0.058,
            GUNMETAL,
        );
    }
    for side in [-1., 1.] {
        let foil = |v: Vec3| vec3(v.y, 0.775 + side * v.z, side * v.x);
        if !mission::has_cabin(u) {
            let [span, sweep, leading] = match u.id.as_str() {
                "sdf_falcon_aa" => [1.622, -0.647, 0.127],
                "sdf_falcon_gunship_at" => [1.398, -0.392, 0.329],
                "sdf_falcon_gunship_rotary" => [1.516, -0.759, -0.047],
                "vanguard_raven_hunter" => [1.789, 0.106, 0.591],
                "vanguard_raven_dropship" => [1.543, 0.074, 0.779],
                "vanguard_raven_aa" => [1.882, 0.342, 0.755],
                "vanguard_command_lift" => [1.407, -0.261, 0.491],
                _ => [1.284, -0.574, 0.129],
            };
            let marks = [
                (0.493, paint),
                (0.59, BONE),
                (0.674, paint),
                (0.771, BONE),
                (0.931, paint),
                (1., GUNMETAL),
            ];
            let edge = [(0.94, paint), (1., GUNMETAL)];
            striped(
                hull,
                [0.286, -0.765, 0.524, 0.111],
                [span, sweep, leading, 0.061],
                foil,
                if vanguard { &edge } else { &marks },
            );
            if vanguard {
                let cx = 0.33 * (sweep + leading) - 0.036;
                hull.insignia(
                    vec3(cx, 0.854, side * (0.687 * span + 0.088)),
                    Quat::from_rotation_y(-side * 0.642) * Quat::from_rotation_x(side * 0.032),
                    0.413,
                    0.567,
                    true,
                );
                // The rear rail stays under the spar as the tip sweeps ahead.
                hull.prism(
                    [
                        [-0.561, side * 0.522],
                        [-0.316, side * 1.197],
                        [sweep + 0.154, side * (span - 0.096)],
                        [0.451, side * 0.673],
                    ],
                    0.704,
                    0.765,
                    GUNMETAL,
                );
                striped(
                    hull,
                    [span - 0.15, sweep, leading, 0.053],
                    [span + 0.234, sweep + 0.134, leading + 0.069, 0.018],
                    |v| foil(v) + Vec3::Y * ((v.x - span + 0.15) * 0.83),
                    &[(0.47, paint), (0.61, BONE), (1., DARK)],
                );
            }
            let centre = vec3(0.5 * (sweep + leading), 0.775, span * side);
            hull.tube(centre, leading - sweep + 0.104, 0.072, DARK);
            hull.tube(
                vec3(leading + 0.064, 0.775, span * side),
                0.048,
                0.052,
                light,
            );
        }
        if !command && !mission::has_cabin(u) {
            let armoured = matches!(
                u.id.as_str(),
                "sdf_falcon_gunship_rotary" | "vanguard_raven_dropship"
            );
            let z = if armoured { 0.659 } else { 0.53 };
            skin(
                hull,
                &[
                    [-1.335, 0.679, 0.966, 0.068],
                    [-0.617, 0.474, 1.175, 0.175],
                    [0.488, 0.451, 0.997, 0.169],
                    [1.04, 0.594, 0.817, 0.061],
                ],
                |p| p + Vec3::Z * side * (z - p.x * 0.12),
                if armoured { GUNMETAL } else { paint },
            );
            for i in 0..4 {
                let x = -0.5 + i as f32 * 0.099;
                hull.plate(
                    vec3(x, 0.894, side * (z + 0.171 - x * 0.12)),
                    vec3(0.044, 0.232, 0.039),
                    Quat::from_rotation_z(-0.381),
                    if armoured { STEEL } else { DARK },
                );
            }
        }
        if u.id.ends_with("_aa") {
            // Slender sensor booms read cleanly alongside the seeker rails.
            let q = vec3(-0.17, 0.912, 1.378 * side);
            hull.tube(q, 0.772, 0.107, GUNMETAL);
            hull.tube(q + Vec3::X * 0.482, 0.288, 0.064, STEEL);
            hull.tube(q + Vec3::X * 0.649, 0.079, 0.042, light);
        }
    }
}

fn lens<const VANGUARD: bool>(a: &Action) -> Transform {
    let yaw = if a.aimed {
        a.yaw.clamp(-1.24, 1.24)
    } else {
        0.46 * (a.time * 1.37).sin()
    };
    let pitch = if a.aimed {
        a.pitch.clamp(-0.16, 0.19)
    } else {
        -0.065 * (a.time * 1.84).sin()
    };
    let mut pose = hinge(
        vec3(1.49, 0.426, 0.),
        Quat::from_rotation_y(-yaw) * Quat::from_rotation_z(pitch),
    );
    if VANGUARD {
        let extension = (a.speed.abs() * 0.121 + a.kick * 0.087).min(0.143);
        pose.translation.x += extension;
    }
    pose
}

fn stair<const SIDE: i32>(a: &Action) -> Transform {
    let opening = ((a.land - 0.522) / 0.477).clamp(0., 1.).max(a.service);
    let roll = SIDE as f32 * -1.48 * (1. - opening * opening * (3. - 2. * opening));
    hinge(
        vec3(-0.19, 0.267, SIDE as f32 * 0.817),
        Quat::from_rotation_x(roll),
    )
}

fn cargo<const N: usize, const COUNT: usize, const SIDE: i32, const VANGUARD: bool>(
    a: &Action,
) -> Transform {
    if a.load <= N as f32 / COUNT as f32 {
        Transform::from_scale(Vec3::ZERO)
    } else {
        let t = a.service * a.service * (3. - 2. * a.service);
        if VANGUARD {
            Transform::from_xyz(0.093 * t, -0.031 * t, SIDE as f32 * 0.245 * t)
        } else {
            Transform::from_xyz(0., -0.042 * t, SIDE as f32 * 0.166 * t)
        }
    }
}

pub(super) fn cargo_motion(
    index: usize,
    count: usize,
    side: f32,
    vanguard: bool,
) -> fn(&Action) -> Transform {
    fn drawer<const SIDE: i32, const V: bool>(
        count: usize,
        index: usize,
    ) -> fn(&Action) -> Transform {
        match (count, index) {
            (_, 0) => cargo::<0, 1, SIDE, V>,
            (2, 1) => cargo::<1, 2, SIDE, V>,
            (3, 1) => cargo::<1, 3, SIDE, V>,
            _ => cargo::<2, 3, SIDE, V>,
        }
    }
    match (side < 0., vanguard) {
        (true, true) => drawer::<-1, true>(count, index),
        (true, false) => drawer::<-1, false>(count, index),
        (false, true) => drawer::<1, true>(count, index),
        (false, false) => drawer::<1, false>(count, index),
    }
}

pub(super) fn systems(
    out: &mut Outfit,
    hull: &mut Hull,
    u: &UnitType,
    paint: u32,
    light: u32,
    vanguard: bool,
) {
    let mut head = Hull::default();
    super::sensor(&mut head, light);
    if vanguard {
        for side in [-1., 1.] {
            skin(
                &mut head,
                &[
                    [1.316, 0.319, 0.526, 0.034],
                    [1.558, 0.346, 0.538, 0.041],
                    [1.794, 0.406, 0.451, 0.014],
                ],
                |v| v + Vec3::Z * side * 0.184,
                paint,
            );
        }
    }
    out.add(
        head.0.unwrap(),
        0,
        None,
        if vanguard {
            lens::<true>
        } else {
            lens::<false>
        },
    );
    if u.capacity > 0 {
        for side in [-1., 1.] {
            let z = side * 0.817;
            hull.limb(
                vec3(0.121, 0.343, side * 0.572),
                vec3(0.121, 0.278, z),
                0.067,
                0.069,
                GUNMETAL,
            );
            hull.panel([-0.199, 0.267, z], [0.792, 0.065, 0.074], STEEL);
            let mut ramp = Hull::default();
            for x in [-0.538, 0.136] {
                ramp.limb(
                    vec3(x, 0.266, z),
                    vec3(x, 0.094, z + 0.289 * side),
                    0.047,
                    0.059,
                    STEEL,
                );
            }
            for i in 1..=2 {
                let t = i as f32 * 0.5;
                ramp.panel(
                    [-0.198, 0.267 - t * 0.17, z + 0.29 * side * t],
                    [0.714, 0.035, 0.103],
                    if i == 1 { paint } else { GUNMETAL },
                );
                for x in [-0.479, 0.103] {
                    ramp.panel(
                        [x, 0.281 - t * 0.17, z + 0.29 * side * t],
                        [0.074, 0.02, 0.101],
                        BONE,
                    );
                }
            }
            out.add(
                ramp.0.unwrap(),
                0,
                None,
                if side < 0. { stair::<-1> } else { stair::<1> },
            );
        }
    }
}
