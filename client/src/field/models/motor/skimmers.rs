//! The two clear fan throats are common. Balance vanes act on speed and bank,
//! and the nacelle outboard of each intake carries the mission equipment.
use super::*;

fn vane<const RIGHT: bool>(a: &Action) -> Transform {
    let s = if RIGHT { 1. } else { -1. };
    let brake = (-a.speed).max(0.);
    let trim = -0.16 * a.speed + 0.64 * s * a.bank + 0.43 * brake;
    pivot(vec3(-1.271, 0.876, 0.594 * s), Quat::from_rotation_z(trim))
}

fn radiator<const RIGHT: bool>(a: &Action) -> Transform {
    let s = if RIGHT { 1. } else { -1. };
    let vent = (1. - a.age / 0.95).clamp(0., 1.);
    pivot(
        vec3(0.528, 0.902, s * 0.624),
        Quat::from_rotation_x(-s * 0.929 * vent * vent),
    )
}

pub(super) fn dress(out: &mut Outfit, h: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    let id = u.id.as_str();
    // Cantilever each bow rail beyond the camera. The outrider's gun bores
    // sit just above these rails and stay clear even when recoiling.
    h.prism(
        [
            [1.021, -0.377],
            [1.479, -0.359],
            [1.777, 0.],
            [1.479, 0.359],
            [1.021, 0.377],
        ],
        0.742,
        0.931,
        paint,
    );
    h.insignia(vec3(1.418, 0.931, 0.), Quat::IDENTITY, 0.574, 0.645, true);
    for side in [-1., 1.] {
        h.prism(
            [
                [0.921, 0.855 * side],
                [1.192, 0.368 * side],
                [1.635, 0.289 * side],
                [2.192, 0.414 * side],
                [1.396, 0.763 * side],
            ],
            0.543,
            0.706,
            paint,
        );
        let rake = Quat::from_rotation_y(0.413 * side);
        h.plate(
            vec3(1.872, 0.698, 0.49 * side),
            vec3(0.443, 0.055, 0.071),
            rake,
            GUNMETAL,
        );
        h.plate(
            vec3(1.887, 0.724, 0.484 * side),
            vec3(0.335, 0.027, 0.04),
            rake,
            GOLD,
        );
        let yaw = Quat::from_rotation_y(side * 0.39);
        let p = vec3(0.793, 0.709, side * 0.832);
        let hinge = vec3(-1.271, 0.876, side * 0.594);
        h.limb(vec3(-1.03, 0.735, side * 0.334), hinge, 0.14, 0.156, STEEL);
        let mut flap = Hull::default();
        let wing = if id == "vanguard_outrider" {
            0.631
        } else {
            0.404
        };
        flap.armour(
            hinge - Vec3::X * wing * 0.448,
            vec3(wing, 0.077, 0.431),
            yaw,
            0.033,
            paint,
        );
        flap.plate(
            hinge - Vec3::X * wing * 0.448 + yaw * vec3(-wing * 0.262, 0.038, 0.),
            vec3(0.066, 0.023, 0.317),
            yaw,
            BONE,
        );
        out.add(
            flap.0.unwrap(),
            0,
            None,
            if side > 0. {
                vane::<true>
            } else {
                vane::<false>
            },
        );
        match id {
            "vanguard_swift_skimmer_fusion" => {
                // Copper heat exchangers run the length of each chine.
                let vent = vec3(0.628, 0.824, 0.849 * side);
                h.armour(vent, vec3(1.121, 0.237, 0.436), yaw, 0.055, GUNMETAL);
                for i in -3..=3 {
                    h.plate(
                        vent + yaw * vec3(i as f32 * 0.128, 0.091, 0.),
                        vec3(0.061, 0.121, 0.324),
                        yaw,
                        0xcb7851,
                    );
                }
                let mut door = Hull::default();
                door.armour(
                    vent + Vec3::Y * 0.176,
                    vec3(0.882, 0.072, 0.379),
                    yaw,
                    0.025,
                    paint,
                );
                for i in -2..=2 {
                    door.plate(
                        vent + yaw * vec3(i as f32 * 0.137, 0.218, 0.),
                        vec3(0.087, 0.016, 0.244),
                        yaw,
                        DARK,
                    );
                }
                out.add(
                    door.0.unwrap(),
                    0,
                    None,
                    if side > 0. {
                        radiator::<true>
                    } else {
                        radiator::<false>
                    },
                );
            }
            "vanguard_swift_skimmer_auto" => {
                // Paired low ammunition coffers, with banded service doors.
                h.armour(p, vec3(0.958, 0.429, 0.354), yaw, 0.055, paint);
                h.plate(
                    p + yaw * vec3(0., 0., side * 0.186),
                    vec3(0.667, 0.239, 0.056),
                    yaw,
                    DARK,
                );
                for i in -2..=2 {
                    h.plate(
                        p + yaw * vec3(i as f32 * 0.129, 0., side * 0.216),
                        vec3(0.074, 0.173, 0.036),
                        yaw,
                        STEEL,
                    );
                }
                for x in [-0.287, 0.287] {
                    h.plate(
                        p + yaw * vec3(x, 0.215, 0.),
                        vec3(0.064, 0.033, 0.323),
                        yaw,
                        BONE,
                    );
                }
            }
            "vanguard_swift_skimmer_missile" => {
                // Conformal seeker pods project well ahead of the intakes.
                let nose = vec3(1.24, 0.717, 0.811 * side);
                h.limb(p, nose, 0.136, 0.207, STEEL);
                h.armour(
                    nose,
                    vec3(1.149, 0.288, 0.327),
                    Quat::IDENTITY,
                    0.069,
                    paint,
                );
                h.tube(nose + Vec3::X * 0.536, 0.192, 0.161, GUNMETAL);
                h.tube(nose + Vec3::X * 0.642, 0.067, 0.133, GLASS);
                h.tube(nose + Vec3::X * 0.674, 0.032, 0.058, light);
                for x in [-0.238, -0.129, 0.158] {
                    h.plate(
                        nose + Vec3::X * x,
                        vec3(0.066, 0.294, 0.331),
                        Quat::IDENTITY,
                        if x < 0. { STEEL } else { BONE },
                    );
                }
            }
            "vanguard_scout_skimmer" => {
                // Low steps and skid hoops below the glazed boarding hatch.
                let step = vec3(0.111, 0.439, 0.788 * side);
                h.limb(step, p, 0.091, 0.118, STEEL);
                h.armour(
                    step,
                    vec3(1.638, 0.138, 0.254),
                    Quat::IDENTITY,
                    0.046,
                    paint,
                );
                h.plate(
                    step - Vec3::Y * 0.076,
                    vec3(1.318, 0.043, 0.195),
                    Quat::IDENTITY,
                    GUNMETAL,
                );
                h.limb(
                    step - Vec3::X * 0.552,
                    vec3(-0.612, 0.685, 0.564 * side),
                    0.111,
                    0.107,
                    STEEL,
                );
            }
            "vanguard_command_skimmer" => {
                let ear = vec3(0.94, 0.853, 0.736 * side);
                h.armour(ear, vec3(0.778, 0.311, 0.296), yaw, 0.05, paint);
                h.plate(
                    ear + yaw * vec3(0., 0.162, 0.),
                    vec3(0.589, 0.053, 0.171),
                    yaw,
                    DARK,
                );
                h.plate(
                    ear + yaw * vec3(0., 0.188, 0.),
                    vec3(0.461, 0.019, 0.091),
                    yaw,
                    light,
                );
            }
            _ => {
                // An open cheek saddle exposes the recoiling scout guns.
                h.armour(
                    vec3(1.167, 0.827, 0.539 * side),
                    vec3(0.525, 0.184, 0.263),
                    Quat::IDENTITY,
                    0.047,
                    GUNMETAL,
                );
                h.panel([1.244, 0.93, 0.539 * side], [0.276, 0.061, 0.147], paint);
            }
        }
    }
}
