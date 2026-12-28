use super::*;

/// Engine, flatbed and enclosed troop car. Coordinates here are in metres.
pub(in crate::field) fn rolling_stock(team: usize) -> [Mesh; 3] {
    let (paint, light) = [(0x2673ae, AZURE), (0xb4452c, EMBER)][team];
    std::array::from_fn(|part| {
        let mut h = Hull::default();
        h.panel([0., 1.32, 0.], [19.2, 0.65, 5.6], GUNMETAL);
        // Couplers meet at the 20.2 m spacing used on the freight line.
        h.panel([0., 1.1, 0.], [20.2, 0.4, 1.2], DARK);
        for side in [-1., 1.] {
            h.panel([0., 1.63, side * 2.8], [19., 0.36, 0.12], paint);
            h.panel([0., 0.876, side * 2.31], [6.94, 0.701, 0.599], DARK);
            h.panel([0., 0.878, side * 2.616], [6.43, 0.459, 0.092], GUNMETAL);
            for x in [-2.486, 0., 2.486] {
                h.panel([x, 0.859, side * 2.672], [0.176, 0.634, 0.117], STEEL);
            }
            for axle in [-6.5, 6.5] {
                h.panel([axle, 0.72, side * 1.9], [4.9, 0.63, 0.86], DARK);
                h.panel([axle, 0.779, side * 2.528], [3.661, 0.323, 0.207], GUNMETAL);
                for x in [axle - 1.35, axle + 1.35] {
                    h.add(
                        Cylinder::new(0.72, 0.46).mesh().resolution(12).build(),
                        Transform::from_xyz(x, 0.72, side * 2.25)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        STEEL,
                    );
                    h.panel([x, 0.72, side * 2.655], [0.532, 0.498, 0.193], DARK);
                    h.panel([x, 0.72, side * 2.762], [0.296, 0.258, 0.087], STEEL);
                }
            }
        }
        match part {
            0 => {
                h.panel([-1., 2.94, 0.], [16., 2.8, 4.62], paint);
                h.panel([-3., 4.39, 0.], [11.96, 0.46, 4.63], GUNMETAL);
                h.panel([4.9, 4.31, 0.], [4.9, 2.86, 5.14], STEEL);
                h.panel([4.9, 5.692, 0.], [5.026, 0.16, 5.241], GUNMETAL);
                h.armour(
                    vec3(4.9, 5.956, 0.),
                    vec3(5.41, 0.581, 5.51),
                    Quat::IDENTITY,
                    0.248,
                    paint,
                );
                h.armour(
                    vec3(7.5, 2.46, 0.),
                    vec3(3.23, 1.7, 4.8),
                    Quat::IDENTITY,
                    0.42,
                    GUNMETAL,
                );
                h.panel([9.013, 2.261, 0.], [0.356, 0.641, 2.74], DARK);
                // Hooded twin headlamp and a maintenance hatch behind it.
                h.armour(
                    vec3(7.121, 6.353, 0.),
                    vec3(0.866, 0.566, 1.313),
                    Quat::IDENTITY,
                    0.114,
                    GUNMETAL,
                );
                h.panel([7.259, 6.662, 0.], [0.852, 0.113, 1.459], paint);
                for side in [-1., 1.] {
                    h.tube(vec3(7.557, 6.377, 0.278 * side), 0.181, 0.231, STEEL);
                    h.tube(vec3(7.661, 6.377, 0.278 * side), 0.064, 0.167, BONE);
                    // Short exhaust walk and two rows of lifting ears.
                    h.panel([-4.505, 4.653, 1.908 * side], [7.272, 0.127, 0.483], STEEL);
                    for x in [-7.813, -4.492, -1.117] {
                        h.handrail(
                            vec3(x, 4.735, 1.899 * side),
                            Quat::IDENTITY,
                            0.406,
                            GUNMETAL,
                        );
                    }
                    h.panel([5.934, 5.528, 2.622 * side], [2.777, 0.132, 0.421], paint);
                }
                h.collar(vec3(4.78, 6.31, 0.), 1.01, 0.19, GUNMETAL);
                h.collar(vec3(4.78, 6.445, 0.), 0.773, 0.131, STEEL);
                h.panel([4.78, 6.527, 0.], [0.144, 0.135, 0.903], DARK);
                h.panel([7.41, 4.026, 0.], [0.368, 1.621, 4.641], STEEL);
                for side in [-1., 1.] {
                    // Paired air horns sit on saddles above the cab.
                    let horn = vec3(5.72, 6.478, 1.484 * side);
                    h.panel([horn.x, 6.338, horn.z], [0.363, 0.241, 0.281], DARK);
                    h.tube(horn, 1.081, 0.143, GUNMETAL);
                    h.tube(horn + Vec3::X * 0.484, 0.306, 0.217, STEEL);
                    h.tube(horn + Vec3::X * 0.632, 0.058, 0.172, DARK);
                    pilot(&mut h, side, paint, light);
                    walkway(&mut h, side);
                    // Cab fleet number, toe plate and recessed latches.
                    let face =
                        Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI });
                    h.panel([5.633, 3.391, 2.579 * side], [2.641, 0.96, 0.089], paint);
                    h.stencil(vec3(5.832, 3.414, side * 2.637), face, 0.595, 82);
                    h.handrail(
                        vec3(3.471, 4.117, 2.668 * side),
                        Quat::from_rotation_x(side * FRAC_PI_2),
                        0.478,
                        STEEL,
                    );
                    h.panel([3.478, 3.506, side * 2.639], [0.916, 0.265, 0.04], STEEL);
                    for z in [-0.681, 0.681] {
                        h.panel([0.5 + z, 5.317, side * 0.86], [0.128, 0.159, 0.648], paint);
                    }
                    let angle = Quat::from_rotation_z(0.186);
                    let window = vec3(7.507, 4.561, side * 1.18);
                    h.plate(window, vec3(0.298, 1.652, 2.186), angle, DARK);
                    h.plate(
                        window + angle * Vec3::X * 0.165,
                        vec3(0.083, 1.416, 1.933),
                        angle,
                        GLASS,
                    );
                    h.plate(
                        window + angle * vec3(0.213, 0.476, 0.),
                        vec3(0.019, 0.322, 1.938),
                        angle,
                        0x386580,
                    );
                    h.panel([5.64, 4.75, side * 2.59], [2.72, 1.12, 0.15], GLASS);
                    h.panel([5.252, 4.75, side * 2.661], [0.191, 1.171, 0.085], GUNMETAL);
                    h.panel(
                        [3.478, 4.118, side * 2.574],
                        [1.167, 2.191, 0.126],
                        GUNMETAL,
                    );
                    h.panel([3.478, 4.739, side * 2.645], [0.824, 0.693, 0.109], GLASS);
                    for x in [3.043, 3.918] {
                        h.panel([x, 2.309, side * 2.383], [0.118, 1.472, 0.383], GUNMETAL);
                    }
                    for i in 0..4 {
                        h.panel(
                            [3.478, 1.73 + 0.376 * i as f32, side * 2.584],
                            [1.051, 0.151, 0.427],
                            STEEL,
                        );
                    }
                    h.panel([7.471, 5.59, side * 1.58], [0.339, 0.43, 0.86], BONE);
                    h.panel([-3.2, 2.13, side * 2.326], [11.3, 0.234, 0.104], light);
                }
                for x in [-6.3, -2.7] {
                    cooling_fan(&mut h, x);
                }
                h.panel([0.5, 4.87, 0.], [1.7, 0.8, 2.44], DARK);
                for z in [-0.604, 0.604] {
                    h.collar(vec3(0.5, 5.472, z), 0.51, 0.67, STEEL);
                    h.collar(vec3(0.5, 5.816, z), 0.396, 0.052, DARK);
                }
            }
            1 => flatbed(&mut h),
            _ => {
                h.panel([0., 3.27, 0.], [18.6, 3.5, 5.], STEEL);
                h.panel([0., 5.09, 0.], [18.8, 0.38, 5.18], GUNMETAL);
                h.armour(
                    vec3(0., 5.403, 0.),
                    vec3(2.454, 0.341, 2.012),
                    Quat::IDENTITY,
                    0.099,
                    STEEL,
                );
                h.panel([0., 5.581, 0.], [1.551, 0.091, 0.118], GUNMETAL);
                for side in [-1., 1.] {
                    coach(&mut h, side, paint, light);
                }
            }
        }
        h.0.unwrap()
    })
}

// Armoured pilot splits around the drawbar. The blades rake back at their
// outer ends, leaving the coupler as the only part that meets the next car.
fn pilot(h: &mut Hull, side: f32, paint: u32, light: u32) {
    let turn = Quat::from_rotation_y(side * 0.136);
    let plough = vec3(9.609, 0.715, 1.645 * side);
    h.plate(plough, vec3(0.238, 0.947, 2.044), turn, GUNMETAL);
    h.plate(
        plough + turn * vec3(0.113, -0.388, 0.),
        vec3(0.11, 0.189, 2.043),
        turn,
        STEEL,
    );
    for i in -1..=1 {
        h.plate(
            plough + turn * vec3(0.139, 0., i as f32 * 0.478),
            vec3(0.066, 0.429, 0.241),
            turn * Quat::from_rotation_x(-side * 0.58),
            0xf1ae46,
        );
    }
    h.panel([9.562, 1.412, 1.719 * side], [0.377, 0.654, 1.576], DARK);
    h.panel([9.761, 1.46, 1.707 * side], [0.086, 0.298, 1.278], paint);
    h.panel([9.81, 1.456, 2.016 * side], [0.091, 0.176, 0.419], light);
    h.panel([9.16, 2.36, 0.712 * side], [0.198, 0.263, 1.036], light);
    h.plate(
        vec3(8.187, 3.319, 0.716 * side),
        vec3(0.698, 0.073, 0.235),
        Quat::from_rotation_y(side * 0.616),
        BONE,
    );
}

// A clear side walk from the cab to the radiator bank. The handrail
// returns down to the deck at the foot of the crew ladder.
fn walkway(h: &mut Hull, side: f32) {
    let edge = 2.72 * side;
    h.panel([-3.041, 1.814, 2.469 * side], [11.786, 0.136, 0.662], STEEL);
    h.panel([-3.24, 2.737, edge], [11.35, 0.091, 0.087], 0xe4a541);
    for i in 0..6 {
        h.panel(
            [-8.866 + i as f32 * 2.252, 2.294, edge],
            [0.088, 0.917, 0.071],
            STEEL,
        );
    }
    h.limb(
        vec3(2.391, 2.737, edge),
        vec3(2.957, 1.845, edge),
        0.109,
        0.112,
        0xe4a541,
    );
    h.panel([-5.48, 3.594, side * 2.358], [6.036, 1.138, 0.148], DARK);
    for i in 0..4 {
        h.panel(
            [-5.48, 3.121 + i as f32 * 0.303, side * 2.462],
            [5.901, 0.123, 0.147],
            GUNMETAL,
        );
    }
    for x in [-8.414, -6.496, -4.494, -2.545] {
        h.panel([x, 3.581, side * 2.521], [0.113, 1.181, 0.127], STEEL);
    }
    for i in 0..4 {
        let x = -1.683 + i as f32 * 1.113;
        h.panel([x, 3.468, 2.364 * side], [1.058, 1.482, 0.143], GUNMETAL);
        h.panel([x, 3.401, 2.453 * side], [0.881, 1.162, 0.115], STEEL);
        h.panel([x, 3.701, 2.519 * side], [0.613, 0.13, 0.068], DARK);
    }
}

fn cooling_fan(h: &mut Hull, x: f32) {
    let hub = vec3(x, 4.848, 0.);
    h.collar(hub - Vec3::Y * 0.147, 1.49, 0.274, STEEL);
    h.collar(hub, 1.277, 0.124, DARK);
    h.collar(hub + Vec3::Y * 0.077, 0.414, 0.158, STEEL);
    for z in [-0.59, 0.59] {
        h.panel([x, 5.027, z], [2.447, 0.097, 0.108], STEEL);
        for dx in [-1.139, 1.139] {
            h.panel([x + dx, 4.913, z], [0.148, 0.208, 0.136], STEEL);
        }
    }
}

// The locomotive shares the nine-blade impeller with the ducted fans.
// Both coolers sit inside the 1.277 m intake lip, under the guard bars.
pub(in crate::field) fn engine_fans(time: f32) -> [Transform; 2] {
    [(-6.3, 5.6), (-2.7, -5.2)].map(|(x, rate)| {
        Transform::from_xyz(x, 4.897, 0.)
            .with_rotation(Quat::from_rotation_y(
                (time * rate).rem_euclid(std::f32::consts::TAU),
            ))
            .with_scale(vec3(1.796, 0.29, 1.796))
    })
}

// Steel deck panels span the four recessed tie-down tracks. Anchor points
// remain flush with the 1.75 m loading plane used by freight::trains.
fn flatbed(h: &mut Hull) {
    for side in [-1., 1.] {
        for z in [0.66, 2.22] {
            h.panel([0., 1.675, z * side], [17.62, 0.065, 0.278], DARK);
            for n in -4..=4 {
                h.panel(
                    [n as f32 * 1.931, 1.705, z * side],
                    [0.311, 0.086, 0.178],
                    0xd89334,
                );
            }
        }
        for n in -4..=4 {
            let x = n as f32 * 1.93;
            h.panel([x, 1.693, side * 1.44], [1.853, 0.114, 1.299], STEEL);
            h.panel([x, 1.693, side * 2.508], [1.861, 0.114, 0.313], STEEL);
            h.panel([x, 1.733, side * 2.784], [0.388, 0.214, 0.149], DARK);
            h.panel([x, 1.839, side * 2.784], [0.242, 0.111, 0.127], 0xe4a541);
        }
        let x = 9. * side;
        h.panel([x, 1.92, 0.], [0.46, 0.7, 5.33], STEEL);
        h.panel([x, 2.258, 0.], [0.409, 0.068, 4.992], DARK);
        for i in -3..=3 {
            h.plate(
                vec3(x, 2.302, i as f32 * 0.695),
                vec3(0.329, 0.047, 0.223),
                Quat::from_rotation_y(0.51),
                if i == 0 { BONE } else { 0xf2ac43 },
            );
        }
    }
    for i in -5..=5 {
        h.panel(
            [i as f32 * 1.554, 1.688, 0.],
            [1.419, 0.124, 1.022],
            0x796955,
        );
    }
}

fn coach(h: &mut Hull, side: f32, paint: u32, light: u32) {
    // Corrugated bellows terminate short of the knuckle coupler at each end.
    h.panel([9.5 * side, 3.304, 0.], [0.649, 3.111, 2.536], DARK);
    for x in [9.431, 9.658, 9.855] {
        for z in [-1.253, 1.253] {
            h.panel([x * side, 3.191, z], [0.12, 3.122, 0.167], GUNMETAL);
        }
        h.panel([x * side, 4.841, 0.], [0.12, 0.178, 2.662], GUNMETAL);
    }
    h.panel([9.792 * side, 3.117, 0.], [0.127, 2.801, 1.942], GUNMETAL);
    h.panel([9.866 * side, 3.849, 0.], [0.052, 0.731, 1.289], GLASS);
    for z in [-1.852, 1.852] {
        h.panel([9.335 * side, 4.402, z], [0.124, 0.357, 0.465], DARK);
        h.panel([9.408 * side, 4.413, z], [0.079, 0.169, 0.277], light);
    }
    h.panel([0., 3.98, side * 2.53], [18.55, 1.25, 0.15], paint);
    h.panel([0., 4.792, side * 2.554], [18.34, 0.094, 0.155], STEEL);
    for end in [-1., 1.] {
        h.panel(
            [end * 5.756, 2.413, side * 2.538],
            [6.758, 0.109, 0.157],
            paint,
        );
        h.panel(
            [end * 5.756, 2.793, side * 2.538],
            [6.758, 0.109, 0.157],
            GUNMETAL,
        );
        h.panel(
            [end * 8.945, 3.969, side * 2.629],
            [0.256, 1.214, 0.107],
            BONE,
        );
        h.panel([end, 3.269, side * 2.615], [1.935, 2.944, 0.197], GUNMETAL);
        h.panel(
            [end * 0.222, 2.834, side * 2.721],
            [0.111, 0.622, 0.124],
            STEEL,
        );
        for y in [2.084, 3.744] {
            h.panel(
                [end * 2.091, y, side * 2.674],
                [0.091, 0.111, 0.366],
                0xe4a541,
            );
        }
        h.panel(
            [end * 2.091, 2.916, side * 2.836],
            [0.085, 1.744, 0.082],
            0xe4a541,
        );
    }
    h.panel([0., 1.746, side * 2.73], [4.314, 0.126, 0.433], STEEL);
    for n in 0..8 {
        let x = n as f32 * 2.251 - 7.8785;
        let z = if x.abs() < 2. { 2.756 } else { 2.641 };
        h.panel([x, 4., z * side], [1.613, 0.917, 0.107], DARK);
        h.panel([x, 4., (z + 0.062) * side], [1.41, 0.706, 0.087], GLASS);
        h.panel(
            [x, 4.219, (z + 0.111) * side],
            [1.413, 0.162, 0.02],
            0x3c708f,
        );
    }

    let duct = vec3(side * 6.174, 5.469, 0.);
    h.armour(
        duct,
        vec3(4.177, 0.489, 3.239),
        Quat::IDENTITY,
        0.221,
        paint,
    );
    h.panel([duct.x, 5.728, 0.], [2.662, 0.091, 1.871], DARK);
    for i in -2..=2 {
        h.panel(
            [duct.x + 0.532 * i as f32, 5.81, 0.],
            [0.247, 0.12, 1.722],
            STEEL,
        );
    }
    h.panel([side * 1.782, 5.311, 0.], [0.551, 0.135, 4.852], BONE);
    for x in [-5.712, 5.712] {
        h.panel([x, 5.313, side * 2.091], [6.311, 0.154, 0.222], STEEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(mesh: &Mesh) -> impl Iterator<Item = Vec3> + '_ {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .copied()
            .map(Vec3::from)
    }

    #[test]
    fn radiator_blades_are_separate_from_the_stationary_grilles() {
        let [engine, _, _] = rolling_stock(0);
        assert!(!points(&engine).any(|p| {
            let radius = (p.xz() - vec2(-6.3, 0.)).length();
            (0.52..1.24).contains(&radius) && (4.915..4.977).contains(&p.y)
        }));
    }

    #[test]
    fn moving_blades_clear_the_guard_at_all_angles() {
        let fan = impeller();
        for time in [0., 0.4, 0.77, 1.24] {
            for pose in engine_fans(time) {
                for p in points(&fan) {
                    let p = pose.transform_point(p);
                    assert!((4.91..4.977).contains(&p.y));
                    assert!(p.xz().distance(pose.translation.xz()) < 1.273);
                }
            }
        }
    }

    #[test]
    fn plough_and_gangways_clear_the_couplers() {
        let [engine, wagon, coach] = rolling_stock(0);
        for side in [-1., 1.] {
            for car in [&engine, &wagon, &coach] {
                assert!(points(car).any(|p| (p.x * side - 10.1).abs() < 0.001));
                assert!(
                    points(car).all(|p| p.y >= -0.001 && (p.x.abs() < 10. || p.z.abs() < 0.65))
                );
            }
            assert!(points(&engine).any(|p| p.x > 9.47 && p.y < 0.48 && p.z * side > 1.8));
            assert!(points(&coach).any(|p| p.x * side > 9.73 && p.z.abs() > 1. && p.y > 4.));
        }
    }

    #[test]
    fn four_longitudinal_tie_down_channels_reach_both_ends_of_the_deck() {
        let [_, wagon, _] = rolling_stock(0);
        for side in [-1., 1.] {
            for track in [0.66, 2.22] {
                assert!(wagon.triangles().unwrap().any(|face| {
                    let [a, b, c] = face.vertices;
                    (a.x.max(b.x).max(c.x) - a.x.min(b.x).min(c.x)) > 16.
                        && [a, b, c]
                            .iter()
                            .all(|p| (p.z * side - track).abs() < 0.18 && p.y > 1.65 && p.y < 1.75)
                }));
            }
        }
    }
}
