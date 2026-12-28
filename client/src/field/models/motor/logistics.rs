//! Cargo, armoured doors and field communications.
use super::*;

fn scanner<const BASE: bool>(out: &mut Outfit, h: &mut Hull, paint: u32, light: u32) {
    let p = sensor_pivot::<BASE>();
    h.collar(p - Vec3::Y * 0.24, 0.159, 0.491, STEEL);
    h.collar(p - Vec3::Y * 0.129, 0.224, 0.144, paint);
    let mut head = Hull::default();
    head.collar(p, 0.263, 0.131, GUNMETAL);
    head.armour(
        p + Vec3::Y * 0.142,
        vec3(0.435, 0.268, 0.719),
        Quat::IDENTITY,
        0.058,
        paint,
    );
    head.plate(
        p + vec3(0.223, 0.136, 0.),
        vec3(0.04, 0.147, 0.485),
        Quat::IDENTITY,
        DARK,
    );
    for (z, r, c) in [(-0.142, 0.062, light), (0.068, 0.094, GLASS)] {
        head.tube(p + vec3(0.247, 0.139, z), 0.068, r * 1.27, STEEL);
        head.tube(p + vec3(0.28, 0.139, z), 0.032, r, c);
    }
    head.handrail(p + Vec3::Y * 0.274, Quat::IDENTITY, 0.185, STEEL);
    out.add(head.0.unwrap(), 0, None, |a| {
        let sweep = if BASE {
            0.62 * a.time
        } else {
            1.13 * (a.time * 1.03).sin() * (1. - 0.78 * a.speed.abs())
        };
        pivot(sensor_pivot::<BASE>(), Quat::from_rotation_y(sweep))
    });
}

fn sensor_pivot<const BASE: bool>() -> Vec3 {
    if BASE {
        vec3(-0.715, 2.297, 1.231)
    } else {
        vec3(-0.926, 1.982, 0.)
    }
}

fn cargo<const THRESHOLD: u8>(a: &Action) -> Transform {
    let threshold = f32::from(THRESHOLD) * 0.01;
    if a.load <= threshold {
        return Transform::from_scale(Vec3::ZERO);
    }
    // The conveyor advances the next crate towards the tail lift as
    // the queue clears, with a final short hoist before the hand-off.
    let travel = (0.66 - a.load).max(0.) * 3.;
    let pick = (1.0 - (a.load - threshold) / 0.18).clamp(0., 1.);
    Transform::from_xyz(-travel - 0.106 * pick, 0.114 * pick * pick * a.service, 0.)
}

fn signal<const MARK: u8>(a: &Action) -> Transform {
    if a.load > f32::from(MARK) * 0.01 {
        Transform::IDENTITY
    } else {
        Transform::from_scale(Vec3::ZERO)
    }
}

// The logistics pool uses the issuing faction’s cab and loader, keeping
// the same pallet spacing on both sides for every truck capacity.
fn cab(h: &mut Hull, paint: u32, vanguard: bool) {
    if vanguard {
        h.prism(
            [
                [0.844, -0.917],
                [1.691, -0.94],
                [2.419, -0.361],
                [2.419, 0.361],
                [1.691, 0.94],
                [0.844, 0.917],
            ],
            2.101,
            2.32,
            paint,
        );
        for s in [-1., 1.] {
            h.prism(
                [
                    [1.221, 1.163 * s],
                    [1.753, 0.536 * s],
                    [2.467, 0.467 * s],
                    [3.037, 0.694 * s],
                    [2.245, 1.169 * s],
                ],
                0.83,
                1.362,
                paint,
            );
            h.prism(
                [[2.236, 1.104 * s], [2.56, 0.578 * s], [2.989, 0.7 * s]],
                1.36,
                1.401,
                GUNMETAL,
            );
            let yaw = Quat::from_rotation_y(s * 0.54);
            h.plate(
                vec3(2.745, 1.402, 0.827 * s),
                vec3(0.394, 0.051, 0.079),
                yaw,
                GOLD,
            );
            h.plate(
                vec3(2.313, 1.884, 0.478 * s),
                vec3(0.141, 0.161, 0.729),
                Quat::from_rotation_y(-s * 0.231),
                GUNMETAL,
            );
            h.plate(
                vec3(2.388, 1.885, 0.492 * s),
                vec3(0.053, 0.053, 0.593),
                Quat::from_rotation_y(-s * 0.231),
                GOLD,
            );
        }
    } else {
        h.armour(
            vec3(1.598, 2.211, 0.),
            vec3(1.446, 0.218, 1.334),
            Quat::IDENTITY,
            0.071,
            paint,
        );
        h.armour(
            vec3(2.452, 0.839, 0.),
            vec3(0.343, 0.417, 2.23),
            Quat::IDENTITY,
            0.071,
            GUNMETAL,
        );
        h.panel([2.379, 1.865, 0.], [0.143, 0.148, 1.893], DARK);
        h.panel([2.455, 1.858, 0.], [0.03, 0.064, 1.619], MINT);
        for s in [-1., 1.] {
            h.armour(
                vec3(2.365, 1.137, 0.895 * s),
                vec3(0.537, 0.528, 0.476),
                Quat::IDENTITY,
                0.049,
                paint,
            );
            h.panel([2.637, 1.256, 0.894 * s], [0.033, 0.108, 0.307], MINT);
            h.panel([2.63, 0.836, 0.334 * s], [0.053, 0.313, 0.156], BONE);
        }
    }
    h.insignia(
        vec3(1.62, 2.321, 0.),
        Quat::IDENTITY,
        1.115,
        1.131,
        vanguard,
    );
}

fn canopy(h: &mut Hull, paint: u32, vanguard: bool) {
    if vanguard {
        h.prism(
            [
                [-2.093, -1.149],
                [-0.47, -0.874],
                [0.648, 0.],
                [-0.47, 0.874],
                [-2.093, 1.149],
            ],
            1.832,
            2.156,
            paint,
        );
        for s in [-1., 1.] {
            h.prism(
                [
                    [-1.973, 1.622 * s],
                    [-1.462, 1.17 * s],
                    [-0.611, 1.01 * s],
                    [0.832, 1.119 * s],
                    [-0.246, 1.741 * s],
                ],
                1.831,
                2.079,
                GUNMETAL,
            );
            h.plate(
                vec3(0.331, 2.079, 1.326 * s),
                vec3(0.791, 0.051, 0.097),
                Quat::from_rotation_y(0.524 * s),
                GOLD,
            );
        }
    } else {
        h.armour(
            vec3(-0.752, 1.993, 0.),
            vec3(2.63, 0.326, 1.77),
            Quat::IDENTITY,
            0.068,
            paint,
        );
        h.panel([0.559, 2.012, 0.], [0.079, 0.137, 1.461], DARK);
        h.panel([0.605, 2.016, 0.], [0.037, 0.063, 1.357], MINT);
        for s in [-1., 1.] {
            h.armour(
                vec3(0.229, 2.007, s * 1.398),
                vec3(0.905, 0.344, 0.884),
                Quat::IDENTITY,
                0.065,
                paint,
            );
            h.panel([0.685, 2.062, s * 1.396], [0.046, 0.071, 0.562], MINT);
        }
    }
    h.insignia(
        vec3(-0.797, 2.157, 0.),
        Quat::IDENTITY,
        1.827,
        1.455,
        vanguard,
    );
}

fn barrier<const SWING: bool>(a: &Action) -> Transform {
    let hinge = vec3(2.381, 0.871, -0.781);
    let angle = 1.47 * a.service;
    pivot(
        hinge,
        if SWING {
            Quat::from_rotation_y(angle)
        } else {
            Quat::from_rotation_x(-angle)
        },
    )
}

fn platform<const HYDRAULIC: bool>(a: &Action) -> Transform {
    let hinge = vec3(-2.554, 0.981, 0.);
    let lift = if HYDRAULIC {
        0.321 * (2.0 * a.service - 1.).max(0.)
    } else {
        0.
    };
    let angle = if HYDRAULIC {
        (a.service * 2.).min(1.)
    } else {
        a.service
    };
    // Draw the heel into the two vertical guides before it leaves the
    // folding brackets. The SDF platform remains at bed height.
    let t = (lift / 0.096).min(1.);
    let slide = 0.14 * t * t * (3. - 2. * t);
    Transform::from_xyz(slide, -lift, 0.) * pivot(hinge, Quat::from_rotation_z(FRAC_PI_2 * angle))
}

pub(super) fn stores(out: &mut Outfit, u: &UnitType, paint: u32, light: u32, vanguard: bool) {
    let mut deck = Hull::default();
    if u.id == "support_fob" {
        canopy(&mut deck, paint, vanguard);
        scanner::<true>(out, &mut deck, paint, light);
        // Twin guide posts and an overhead rail keep the approach open.
        for side in [-1., 1.] {
            deck.panel([1.25, 1.207, side * 0.884], [0.137, 1.897, 0.153], GUNMETAL);
            deck.panel([1.25, 1.821, side * 0.884], [0.177, 0.662, 0.198], paint);
            deck.panel([1.341, 1.867, side * 0.884], [0.047, 0.149, 0.114], light);
        }
        deck.panel([1.251, 2.13, 0.], [0.234, 0.191, 1.968], STEEL);
        let mut hoist = Hull::default();
        hoist.armour(
            vec3(1.245, 2.177, -0.524),
            vec3(0.495, 0.265, 0.352),
            Quat::IDENTITY,
            0.041,
            0xe8a44a,
        );
        hoist.panel([1.398, 1.988, -0.524], [0.079, 0.221, 0.133], DARK);
        hoist.collar(vec3(1.398, 1.865, -0.524), 0.097, 0.099, STEEL);
        out.add(hoist.0.unwrap(), 0, None, |a| {
            Transform::from_xyz(
                0.,
                0.,
                0.524 * a.service * (1. + 0.57 * (a.time * 2.8).sin()),
            )
        });
        // Exterior stock gauge, always visible even with the gate up.
        for n in 0..3 {
            deck.panel(
                [1.701 + 0.263 * n as f32, 1.562, -1.047],
                [0.203, 0.152, 0.19],
                DARK,
            );
            let mut status = Hull::default();
            status.panel(
                [1.701 + 0.263 * n as f32, 1.636, -1.047],
                [0.146, 0.065, 0.117],
                light,
            );
            out.add(
                status.0.unwrap(),
                0,
                None,
                match n {
                    0 => signal::<0>,
                    1 => signal::<33>,
                    _ => signal::<66>,
                },
            );
        }
        // The barrier swings clear of the entry during loading.
        let hinge = vec3(2.381, 0.871, -0.781);
        deck.collar(hinge - Vec3::Y * 0.241, 0.072, 0.586, STEEL);
        deck.collar(hinge, 0.103, 0.153, paint);
        let mut gate = Hull::default();
        gate.plate(
            hinge + Vec3::Z * 0.74,
            vec3(0.064, 0.109, 1.511),
            Quat::IDENTITY,
            BONE,
        );
        for i in 0..5 {
            gate.plate(
                hinge + Vec3::Z * (0.18 + 0.286 * i as f32),
                vec3(0.071, 0.125, 0.137),
                Quat::from_rotation_x(0.17),
                0xe77c26,
            );
        }
        out.add(
            gate.0.unwrap(),
            0,
            None,
            if vanguard {
                barrier::<true>
            } else {
                barrier::<false>
            },
        );
    } else {
        cab(&mut deck, paint, vanguard);
        let mut drums = Hull::default();
        drums.drums();
        if u.supply_capacity > 1000 {
            // Upper compression bars and a spare row of cans for the heavy haul.
            for side in [-1., 1.] {
                drums.panel([-0.79, 2.039, 0.449 * side], [0.736, 0.331, 0.498], paint);
                for z in [-0.172, 0.172] {
                    drums.panel(
                        [-0.79, 2.201, 0.449 * side + z],
                        [0.767, 0.069, 0.066],
                        GUNMETAL,
                    );
                }
                drums.panel([-0.79, 2.21, 0.449 * side], [0.204, 0.039, 0.214], BONE);
            }
        }
        // Tail lift stows against the rear gate when on the road.
        let hinge = vec3(-2.554, 0.981, 0.);
        let mut lift = Hull::default();
        lift.plate(
            hinge + Vec3::Y * 0.451,
            vec3(0.08, 0.902, 1.531),
            Quat::IDENTITY,
            GUNMETAL,
        );
        for n in -4..=4 {
            lift.plate(
                hinge + vec3(-0.048, 0.48, n as f32 * 0.158),
                vec3(0.025, 0.658, 0.087),
                Quat::IDENTITY,
                STEEL,
            );
        }
        for s in [-1., 1.] {
            deck.panel([-2.468, 0.983, 0.668 * s], [0.254, 0.123, 0.147], DARK);
            lift.plate(
                hinge + vec3(-0.044, 0.857, 0.485 * s),
                vec3(0.043, 0.095, 0.417),
                Quat::IDENTITY,
                0xff9824,
            );
        }
        out.add(
            lift.0.unwrap(),
            0,
            None,
            if vanguard {
                platform::<true>
            } else {
                platform::<false>
            },
        );
        transport::bogie(out, &mut deck, u.supply_capacity);
        for side in [-1., 1.] {
            deck.panel([-0.833, 1.092, 0.61 * side], [3.046, 0.052, 0.127], STEEL);
            match u.supply_capacity {
                ..=500 => {
                    // Short-haul utility lockers between the widely spaced axles.
                    deck.armour(
                        vec3(-0.56, 0.657, 0.973 * side),
                        vec3(1.685, 0.486, 0.343),
                        Quat::IDENTITY,
                        0.059,
                        paint,
                    );
                    for x in [-0.94, -0.183] {
                        deck.panel([x, 0.652, 1.146 * side], [0.681, 0.331, 0.036], GUNMETAL);
                        deck.panel([x, 0.681, 1.171 * side], [0.231, 0.073, 0.031], STEEL);
                    }
                }
                501..=1000 => {
                    // Raised hoops carry the cover above a standard load.
                    deck.panel([-0.77, 1.628, side * 1.024], [3.212, 0.077, 0.071], paint);
                    for x in [-2.315, -1.312, -0.25, 0.747] {
                        deck.panel([x, 1.492, 1.029 * side], [0.087, 0.346, 0.071], STEEL);
                    }
                }
                _ => {
                    // Paired exhaust stacks with perforated heat shields.
                    let p = vec3(0.877, 1.842, 1.011 * side);
                    deck.collar(p, 0.146, 1.281, STEEL);
                    deck.collar(p + Vec3::Y * 0.665, 0.109, 0.359, GUNMETAL);
                    deck.collar(p + Vec3::Y * 0.844, 0.078, 0.028, DARK);
                    for y in [0.056, 0.172, 0.288, 0.404] {
                        deck.collar(p + Vec3::Y * y, 0.155, 0.059, GUNMETAL);
                    }
                    deck.panel([-0.94, 0.974, 1.1 * side], [2.994, 0.091, 0.203], STEEL);
                }
            }
        }
        let mut beacon = Hull::default();
        beacon.armour(
            vec3(2.307, 2.152, 0.),
            vec3(0.171, 0.129, 0.32),
            Quat::IDENTITY,
            0.034,
            EMBER,
        );
        out.add(beacon.0.unwrap(), 0, None, |a| {
            if a.service > 0.1 && (a.time * 12.).sin() > 0. {
                Transform::IDENTITY
            } else {
                Transform::from_scale(Vec3::ZERO)
            }
        });
        let scale = match u.supply_capacity {
            ..=500 => 0.56,
            501..=1000 => 1.,
            _ => 1.58,
        };
        let mut front = Hull::default();
        let mut rear = Hull::default();
        front.pallet(0.24, 0.85 * scale);
        rear.pallet(-1.82, 0.72 * scale);
        out.add(front.0.unwrap(), 0, None, cargo::<0>);
        out.add(drums.0.unwrap(), 0, None, cargo::<33>);
        out.add(rear.0.unwrap(), 0, None, cargo::<66>);
    }
    if let Some(deck) = deck.0 {
        out.parts.body.merge(&deck).unwrap();
    }
}

fn command_mast(out: &mut Outfit, h: &mut Hull, base: Vec3, paint: u32, light: u32) {
    h.collar(base, 0.157, 0.17, DARK);
    h.collar(base + Vec3::Y * 0.271, 0.089, 0.413, STEEL);
    h.armour(
        base + Vec3::Y * 0.518,
        vec3(0.269, 0.215, 0.82),
        Quat::IDENTITY,
        0.047,
        paint,
    );
    h.panel(
        (base + vec3(0.139, 0.527, 0.)).into(),
        [0.036, 0.091, 0.602],
        light,
    );
    for side in [-1., 1.] {
        let foot = base + vec3(0., 0.589, 0.29 * side);
        let tip = foot + vec3(-0.134, 0.683, 0.112 * side);
        let mut aerial = Hull::default();
        aerial.limb(foot, tip, 0.031, 0.031, GUNMETAL);
        aerial.collar(tip, 0.043, 0.094, BONE);
        h.collar(foot, 0.062, 0.153, STEEL);
        out.add(
            aerial.0.unwrap(),
            0,
            None,
            match (base.x < -1., side > 0.) {
                (true, true) => whip::<true, true>,
                (true, false) => whip::<true, false>,
                (false, true) => whip::<false, true>,
                _ => whip::<false, false>,
            },
        );
    }
}

fn whip<const SKIM: bool, const RIGHT: bool>(a: &Action) -> Transform {
    let s = if RIGHT { 1. } else { -1. };
    let base = if SKIM {
        vec3(-1.267, 1.016, 0.)
    } else {
        vec3(-0.795, 2.17, 0.)
    };
    let flex = 0.183 * a.speed + 0.061 * a.speed.abs() * (a.time * 13.7 + s * 0.65).sin();
    pivot(
        base + vec3(0., 0.589, 0.29 * s),
        Quat::from_rotation_z(flex) * Quat::from_rotation_x(-a.bank * 0.67),
    )
}

pub(super) fn equipment(
    out: &mut Outfit,
    h: &mut Hull,
    u: &UnitType,
    kind: Kind,
    paint: u32,
    light: u32,
) {
    match u.id.as_str() {
        "sdf_scout_carrier" => scanner::<false>(out, h, paint, light),
        "sdf_command_rover" => command_mast(out, h, vec3(-0.795, 2.17, 0.), paint, light),
        "vanguard_command_skimmer" => command_mast(out, h, vec3(-1.267, 1.016, 0.), paint, light),
        "vanguard_scout_skimmer" => {
            h.armour(
                vec3(-0.805, 1.131, 0.),
                vec3(1.136, 0.556, 0.855),
                Quat::IDENTITY,
                0.108,
                paint,
            );
            // Door and coaming meet above a dark cushion with a striped headrest.
            h.panel([-0.811, 1.406, 0.], [0.773, 0.027, 0.587], DARK);
            h.panel([-1.081, 1.419, 0.], [0.119, 0.017, 0.371], GUNMETAL);
            for side in [-1., 1.] {
                h.panel([-0.857, 1.413, 0.136 * side], [0.381, 0.023, 0.039], STEEL);
            }
            let mut hatch = Hull::default();
            hatch.armour(
                vec3(-0.811, 1.437, 0.),
                vec3(0.809, 0.075, 0.628),
                Quat::IDENTITY,
                0.017,
                GUNMETAL,
            );
            hatch.panel([-0.811, 1.476, 0.], [0.63, 0.043, 0.477], GLASS);
            for x in [-1.05, -0.539] {
                hatch.panel([x, 1.501, 0.], [0.071, 0.042, 0.473], STEEL);
            }
            out.add(hatch.0.unwrap(), 0, None, |a| {
                pivot(
                    vec3(-1.21, 1.427, 0.),
                    Quat::from_rotation_z(1.13 * a.service),
                )
            });
        }
        "sdf_transport_truck" | "vanguard_supply_transport" => {
            let canvas = if u.id == "sdf_transport_truck" {
                0x747a59
            } else {
                0x875834
            };
            h.armour(
                vec3(-1.032, 1.814, 0.),
                vec3(1.243, 0.588, 1.622),
                Quat::IDENTITY,
                0.153,
                canvas,
            );
            for x in [-1.504, -1.06, -0.613] {
                h.panel([x, 2.11, 0.], [0.067, 0.047, 1.354], GUNMETAL);
                for side in [-1., 1.] {
                    // Anchor each strap in the side wall below the canvas.
                    h.panel([x, 1.219, 0.884 * side], [0.122, 0.114, 0.282], STEEL);
                    h.panel([x, 1.219, 1.028 * side], [0.081, 0.063, 0.026], DARK);
                    h.limb(
                        vec3(x, 2.106, side * 0.667),
                        vec3(x, 1.219, side * 0.981),
                        0.065,
                        0.044,
                        GUNMETAL,
                    );
                }
            }
            h.panel([-1.659, 1.668, 0.], [0.038, 0.307, 0.746], DARK);
        }
        _ if u.id == "sdf_armored_transport"
            || u.id == "vanguard_storm_transport"
            || u.weapons.len() == 3 =>
        {
            // Three independently replaceable side plates over each sill.
            let outside = if kind == Kind::Carrier { 1.483 } else { 0.944 };
            for side in [-1., 1.] {
                for n in -1..=1 {
                    let p = vec3(n as f32 * 0.765, 1.122, outside * side);
                    let tilt = Quat::from_rotation_x(-side * 0.243);
                    if kind == Kind::Carrier {
                        h.panel([p.x, 1.183, 1.248 * side], [0.157, 0.073, 0.496], STEEL);
                    }
                    h.armour(p, vec3(0.698, 0.359, 0.137), tilt, 0.035, paint);
                    h.plate(
                        p + tilt * vec3(0., 0.018, side * 0.076),
                        vec3(0.574, 0.067, 0.038),
                        tilt,
                        if n == 0 { BONE } else { GUNMETAL },
                    );
                }
            }
        }
        _ => (),
    }
    if u.capacity > 0 && kind != Kind::Scout {
        let mut step = Hull::default();
        let rear = if kind == Kind::Carrier {
            -1.846
        } else {
            -1.608
        };
        step.panel([rear, 0.542, 0.], [0.323, 0.069, 1.327], STEEL);
        for side in [-1., 1.] {
            step.panel(
                [rear + 0.119, 0.601, 0.423 * side],
                [0.436, 0.082, 0.089],
                GUNMETAL,
            );
        }
        for i in -3..=3 {
            step.panel(
                [rear - 0.067, 0.581, i as f32 * 0.159],
                [0.173, 0.022, 0.086],
                DARK,
            );
        }
        out.add(step.0.unwrap(), 0, None, |a| {
            Transform::from_xyz(-0.179 * a.service, -0.132 * a.service, 0.)
        });
    }
}
