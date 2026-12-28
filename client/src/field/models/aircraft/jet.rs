//! Exposed wing geometry. Sweep is a fore/aft displacement measured at the
//! wingtip. The rails, tip lights, hinges and launch points follow that sweep.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Wing {
    pub span: f32,
    shift: f32,
    chord: f32,
    flaps: [fn(&Action) -> Transform; 2],
}

impl Wing {
    pub fn at(self, z: f32) -> f32 {
        self.shift * ((z.abs() - 1.04) / (self.span - 1.04)).clamp(0., 1.)
    }

    pub fn tip(self) -> Vec4 {
        vec4(self.span, -1.15, -1.15 + self.chord, 0.051)
    }
}

pub(super) fn wing(u: Option<&UnitType>) -> Wing {
    // Each hinge follows the actual trailing edge, including the
    // forward sweep on a Talon. Use a static callback for each wing.
    fn roll(a: &Action, side: f32, span: f32, shift: f32) -> Transform {
        let axis = vec3(shift - 0.24, 0., side * (span - 1.04)).normalize();
        let angle = a.bank * 0.63 + side * 0.11 * a.kick;
        hinge(
            vec3(-0.946, 1.056, 1.04 * side),
            Quat::from_axis_angle(axis, angle),
        )
    }
    macro_rules! plan {
        ($span:literal,$shift:literal,$chord:literal) => {
            Wing {
                span: $span,
                shift: $shift,
                chord: $chord,
                flaps: [
                    |a| roll(a, -1., $span, $shift),
                    |a| roll(a, 1., $span, $shift),
                ],
            }
        };
    }
    match u.map(|u| u.id.as_str()).unwrap_or_default() {
        "sdf_nova_aa_ace" => plan!(2.52, -0.33, 0.748),
        "sdf_nova_fighter_asf" => plan!(2.67, -0.49, 0.841),
        "sdf_nova_fighter_bomber" => plan!(2.87, 0.22, 0.76),
        "sdf_nova_fighter_strike" => plan!(2.42, -0.13, 0.89),
        "sdf_nova_fighter_interceptor" => plan!(2.16, -0.65, 0.622),
        "sdf_skyfortress_bomber" => plan!(3.86, 0.17, 0.733),
        "sdf_skyfortress_destroyer" => plan!(3.39, -0.39, 0.674),
        "vanguard_talon_aa" => plan!(2.36, 1.207, 0.493),
        "vanguard_talon_aa_ace" => plan!(2.61, 1.514, 0.467),
        "vanguard_talon_interceptor" => plan!(2.13, 1.813, 0.354),
        "vanguard_talon_strike" => plan!(2.52, 0.941, 0.802),
        "vanguard_star_fighter" => plan!(2.84, 1.862, 0.416),
        "vanguard_titan_bomber" => plan!(3.66, 1.136, 0.841),
        "vanguard_titan_dropship" => plan!(3.275, 1.481, 0.691),
        _ => plan!(2.27, 0., 0.747),
    }
}

pub(super) fn flight_deck(hull: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    // Talons have a chisel nose and a low single-pane hood. A fighter's
    // forward view is uninterrupted by the Titan's heavy windscreen posts.
    let tip = match u.id.as_str() {
        "vanguard_talon_interceptor" => 3.09,
        "vanguard_talon_strike" => 2.42,
        "vanguard_star_fighter" => 2.92,
        _ => 2.693,
    };
    loft(
        hull,
        [0.844, 0.852, 1.251, 0.478],
        |v| v,
        [
            ([1.73, 0.782, 1.172, 0.374], paint),
            ([2.032, 0.806, 1.137, 0.322], GUNMETAL),
            ([tip - 0.21, 0.886, 1.033, 0.164], paint),
            ([tip, 0.92, 0.985, 0.087], DARK),
        ]
        .into_iter(),
    );
    hull.panel([tip, 0.952, 0.], [0.027, 0.027, 0.142], light);
    skin(
        hull,
        &[
            [0.338, 1.194, 1.324, 0.222],
            [0.86, 1.126, 1.55, 0.347],
            [1.491, 1.081, 1.437, 0.273],
            [2.042, 1.049, 1.147, 0.154],
        ],
        |p| p,
        GLASS,
    );
    for side in [-1., 1.] {
        hull.limb(
            vec3(0.831, 1.488, 0.267 * side),
            vec3(1.499, 1.389, 0.21 * side),
            0.042,
            0.052,
            GUNMETAL,
        );
        hull.limb(
            vec3(1.486, 1.39, 0.211 * side),
            vec3(2.04, 1.13, 0.121 * side),
            0.043,
            0.045,
            STEEL,
        );
        hull.plate(
            vec3(1.129, 1.239, 0.383 * side),
            vec3(0.577, 0.071, 0.101),
            Quat::from_rotation_y(side * 0.073),
            DARK,
        );
    }
}

// Fixed airframe features sit far enough apart to survive the overhead view.
pub(super) fn profile(hull: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    let id = u.id.as_str();
    let vanguard = id.starts_with("vanguard_");
    let bomber = id.ends_with("_bomber");
    let interceptor = id.ends_with("_interceptor");
    let star = id == "vanguard_star_fighter";
    let heavy = wing(Some(u)).span > 3.;
    if vanguard && !heavy {
        let height = if star {
            1.033
        } else if interceptor {
            0.737
        } else {
            0.928
        };
        striped(
            hull,
            [0., -1.932, -0.567, 0.096],
            [height, -2.359, -1.771, 0.031],
            |v| vec3(v.y, 1.139 + v.x, -v.z),
            &[
                (0.336, GUNMETAL),
                (0.717, paint),
                (0.794, BONE),
                (1., paint),
            ],
        );
        hull.limb(
            vec3(-2.136, 1.141 + height, 0.),
            vec3(-2.532, 1.141 + height, 0.),
            0.074,
            0.066,
            DARK,
        );
        hull.panel([-2.545, 1.141 + height, 0.], [0.071, 0.057, 0.08], light);
    }
    if interceptor {
        let length = if vanguard { 3.09 } else { 2.72 };
        hull.tube(vec3(length + 0.186, 0.958, 0.), 0.466, 0.026, STEEL);
        hull.tube(vec3(length + 0.155, 0.958, 0.), 0.09, 0.035, DARK);
    }
    for side in [-1., 1.] {
        let foil = |v: Vec3| vec3(v.y + wing(Some(u)).at(v.x), 1.011 + side * v.z, side * v.x);
        if heavy {
            // A twin spar bridge over the Skyfortress exhaust and a long
            // blended trailing edge on the very broad Titan.
            if !vanguard {
                let z = 0.934 * side;
                skin(
                    hull,
                    &[
                        [-2.381, 1.656, 1.773, 0.102],
                        [-1.58, 1.402, 1.745, 0.17],
                        [-1.201, 1.39, 1.587, 0.124],
                    ],
                    |v| v + z * Vec3::Z,
                    paint,
                );
                striped(
                    hull,
                    [0., -2.35, -1.934, 0.06],
                    [1.394, -2.472, -2.099, 0.038],
                    |v| vec3(v.y, 1.732 + side * v.z, side * v.x),
                    &[(0.74, GUNMETAL), (0.87, BONE), (1., paint)],
                );
            } else {
                let extent = if bomber { 3.591 } else { 2.716 };
                striped(
                    hull,
                    [1.152, -1.606, 0.185, 0.136],
                    [
                        extent,
                        if bomber { -1.181 } else { -1.178 },
                        if bomber { -0.398 } else { -0.31 },
                        0.087,
                    ],
                    foil,
                    &[(0.24, paint), (0.31, GUNMETAL), (0.88, paint), (1., STEEL)],
                );
            }
        } else if star {
            striped(
                hull,
                [0.634, -1.434, 0.744, 0.119],
                [2.41, -1.104, -0.521, 0.066],
                foil,
                &[(0.47, paint), (0.58, GUNMETAL), (1., paint)],
            );
        } else if id == "sdf_nova_fighter_asf" || id.ends_with("_ace") && !vanguard {
            striped(
                hull,
                [0.268, 0.977, 1.424, 0.052],
                [1.21, 0.681, 0.802, 0.022],
                |v| vec3(v.y, 1.197 + side * v.z + 0.118 * v.x, side * v.x),
                &[(0.674, paint), (0.794, BONE), (1., GUNMETAL)],
            );
        }
        if id.ends_with("_strike") || bomber {
            let z = 0.597 * side;
            skin(
                hull,
                &[
                    [-1.397, 0.675, 0.969, 0.129],
                    [-0.828, 0.419, 0.891, 0.195],
                    [0.749, 0.5, 0.856, 0.139],
                    [1.131, 0.667, 0.779, 0.042],
                ],
                |v| v + Vec3::Z * z,
                GUNMETAL,
            );
            hull.tube(vec3(-0.15, 0.65, z), 1.156, 0.217, paint);
            for x in [-0.62, 0.22] {
                hull.tube(vec3(x, 0.65, z), 0.069, 0.223, STEEL);
            }
        }
    }
}

// Commanded bank rotates the canards in opposite directions. The front
// edges trim down under braking, unloading the nose before a hard turn.
pub(super) fn foreplane<const SIDE: i32>(a: &Action) -> Transform {
    let trim = 0.065 * a.speed - a.kick * 0.102;
    hinge(
        vec3(1.123, 1.144, 0.),
        Quat::from_rotation_z(trim - SIDE as f32 * a.bank * 0.19),
    )
}

fn brake<const SIDE: i32>(a: &Action) -> Transform {
    let turn = (SIDE as f32 * a.bank).max(0.);
    let angle = -0.6 * turn - 0.23 * a.kick;
    hinge(vec3(-0.291, 1.37, 0.), Quat::from_rotation_z(angle))
}

fn slide_brake<const SIDE: i32>(a: &Action) -> Transform {
    // The inboard panel clears its pocket before pitching into the airflow.
    let slide = (SIDE as f32 * a.bank).max(0.) + a.kick * 0.29;
    let mut pose = hinge(vec3(-0.291, 1.37, 0.), Quat::from_rotation_z(-0.37 * slide));
    pose.translation += vec3(-0.176, 0.055, 0.196 * SIDE as f32) * slide;
    pose
}

fn nozzle<const SIDE: i32>(a: &Action) -> Transform {
    let thrust = (a.speed.abs() + 0.31 * a.bank.abs()).min(1.);
    let mut pose = hinge(
        vec3(-1.818, 1.10, 0.88 * SIDE as f32),
        Quat::from_rotation_z(-a.pitch.clamp(-0.27, 0.27) * 0.53 + SIDE as f32 * 0.125 * a.bank),
    );
    pose.translation.x -= 0.113 * thrust;
    pose
}

pub(super) fn controls(out: &mut Outfit, u: &UnitType, light: u32) {
    let heavy = wing(Some(u)).span > 3.;
    let vanguard = u.id.starts_with("vanguard_");
    let wing = wing(Some(u));
    for side in [-1., 1.] {
        let mut flaps = Hull::default();
        flaperon(&mut flaps, side, wing);
        out.add(
            flaps.0.unwrap(),
            0,
            None,
            wing.flaps[usize::from(side > 0.)],
        );
        let mut brake_panel = Hull::default();
        let angle = Quat::from_rotation_z(0.087);
        let mid = vec3(-0.739, 1.361, side * 0.408);
        if vanguard {
            let z = mid.z;
            brake_panel.prism(
                [
                    [-1.259, z + side * 0.129],
                    [-0.917, z - side * 0.114],
                    [-0.289, z - side * 0.107],
                    [-0.414, z + side * 0.143],
                ],
                1.309,
                1.379,
                STEEL,
            );
            brake_panel.prism(
                [
                    [-1.07, z + side * 0.107],
                    [-0.886, z - side * 0.047],
                    [-0.498, z - side * 0.031],
                ],
                1.361,
                1.398,
                GUNMETAL,
            );
        } else {
            brake_panel.plate(mid, vec3(0.875, 0.041, 0.246), angle, STEEL);
            for i in -1..=1 {
                brake_panel.plate(
                    mid + angle * vec3(0.182 * i as f32, 0.028, 0.),
                    vec3(0.066, 0.026, 0.169),
                    angle,
                    GUNMETAL,
                );
            }
        }
        out.add(
            brake_panel.0.unwrap(),
            0,
            None,
            match (vanguard, side < 0.) {
                (true, true) => slide_brake::<-1>,
                (true, false) => slide_brake::<1>,
                (false, true) => brake::<-1>,
                (false, false) => brake::<1>,
            },
        );
        let mut petals = Hull::default();
        let z = side * 0.88;
        let p = vec3(-1.916, 1.1, z);
        petals.tube(p, 0.132, 0.21, DARK);
        petals.tube(p - Vec3::X * 0.076, 0.025, 0.176, light);
        if vanguard {
            for side in [-1., 1.] {
                skin(
                    &mut petals,
                    &[
                        [-0.297, -0.047, 0.055, 0.021],
                        [-0.067, -0.145, 0.142, 0.052],
                        [0.188, -0.094, 0.082, 0.067],
                    ],
                    |v| p + v + Vec3::Z * side * 0.229,
                    GUNMETAL,
                );
            }
        }
        for i in 0..8 {
            let turn = Quat::from_rotation_x(i as f32 * FRAC_PI_2 * 0.5);
            petals.plate(
                p + turn * Vec3::Y * 0.214,
                vec3(if heavy { 0.189 } else { 0.153 }, 0.041, 0.114),
                turn * Quat::from_rotation_z(0.16),
                STEEL,
            );
        }
        out.add(
            petals.0.unwrap(),
            0,
            None,
            if side < 0. { nozzle::<-1> } else { nozzle::<1> },
        );
    }
}
