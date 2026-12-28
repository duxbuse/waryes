//! Recognition geometry stays on the hull when a turret traverses.
//! The broad SDF bow and the forked Vanguard armour are built on
//! the same driveline, keeping the contact points of the wheel rigs.
use super::*;

pub(super) fn fit(
    out: &mut Outfit,
    h: &mut Hull,
    u: &UnitType,
    kind: Kind,
    paint: u32,
    light: u32,
) {
    if !matches!(
        kind,
        Kind::Guard | Kind::Carrier | Kind::Support | Kind::Radar | Kind::Array
    ) {
        return;
    }
    let tracked = kind == Kind::Carrier;
    let vanguard = u.id.starts_with("vanguard_");
    let rank = u.weapons.len();
    if tracked {
        for s in [-1., 1.] {
            if vanguard {
                // External fuel lockers with two shielded caps.
                h.armour(
                    vec3(-1.219, 1.326, s * 1.19),
                    vec3(0.82, 0.461, 0.43),
                    Quat::IDENTITY,
                    0.057,
                    paint,
                );
                h.panel([-1.21, 1.32, 1.406 * s], [0.623, 0.153, 0.036], DARK);
                for dx in [-0.192, 0.192] {
                    h.collar(vec3(-1.211 + dx, 1.562, 1.19 * s), 0.115, 0.052, GUNMETAL);
                }
            } else {
                // Rolled recovery mat clipped along each rear deck.
                let p = vec3(-1.259, 1.313, s * 1.153);
                h.tube(p, 0.894, 0.168, 0x787854);
                for x in [-0.281, 0.281] {
                    h.tube(p + Vec3::X * x, 0.074, 0.188, GUNMETAL);
                }
                h.tube(p + Vec3::X * 0.442, 0.027, 0.088, DARK);
            }
        }
    }
    if u.capacity > 0 {
        doors(out, h, tracked, vanguard, paint, light);
    }
    if matches!(kind, Kind::Carrier | Kind::Guard) {
        // A sloped mantlet wraps the tall gun post. Different widths
        // are driven by the rotating ring and its elevation envelope.
        let single = u.weapons.first().is_some_and(|w| w.id.ends_with("_pintle"));
        let p = vec3(0.11, 1.719, 0.);
        let radius = if single { 0.266 } else { 0.4 };
        h.collar(p - Vec3::Y * 0.09, radius + 0.064, 0.202, paint);
        h.collar(p + Vec3::Y * 0.064, radius, 0.124, GUNMETAL);
        h.collar(p + Vec3::Y * 0.147, radius - 0.027, 0.048, STEEL);
        for s in [-1., 1.] {
            let y = if tracked { 1.176 } else { 1.161 };
            let z = if tracked { 1.239 } else { 0.937 };
            if rank == 3 {
                // Angled cartridges on the outside of the heavier skirts.
                for i in -1..=1 {
                    let p = vec3(
                        0.763 * i as f32,
                        y + 0.006,
                        (z + if tracked { 0.321 } else { 0.117 }) * s,
                    );
                    h.plate(
                        p,
                        vec3(0.306, 0.206, 0.076),
                        Quat::from_rotation_x(-0.218 * s),
                        GUNMETAL,
                    );
                    for dx in [-0.082, 0.082] {
                        h.plate(
                            p + vec3(dx, 0., 0.041 * s),
                            vec3(0.098, 0.142, 0.046),
                            Quat::from_rotation_x(-0.218 * s),
                            paint,
                        );
                    }
                }
            } else if !single {
                // The mid-series vehicles have a ventilated engine cover.
                let p = vec3(0.088, y, z * s);
                h.armour(p, vec3(1.121, 0.331, 0.241), Quat::IDENTITY, 0.049, paint);
                for i in -2..=2 {
                    h.plate(
                        p + vec3(i as f32 * 0.147, 0., s * 0.121),
                        vec3(0.086, 0.183, 0.022),
                        Quat::from_rotation_z(-0.228),
                        DARK,
                    );
                }
            }
        }
    }
    match u.id.as_str() {
        "sdf_scout_carrier" | "sdf_command_rover" => {
            let p = vec3(1.529, 1.558, -0.012);
            h.armour(p, vec3(0.324, 0.151, 1.08), Quat::IDENTITY, 0.028, DARK);
            for n in -2..=2 {
                h.panel(
                    [1.699, 1.569, n as f32 * 0.183],
                    [0.037, 0.064, 0.127],
                    if u.commander { light } else { BONE },
                );
            }
            if !u.commander {
                // Horizontal rangefinder extending beyond the cabin.
                for s in [-1., 1.] {
                    h.limb(
                        vec3(-1.131, 1.514, 0.636 * s),
                        vec3(-1.394, 1.826, 0.917 * s),
                        0.077,
                        0.087,
                        STEEL,
                    );
                    h.tube(vec3(-1.417, 1.87, 0.917 * s), 0.396, 0.11, paint);
                    h.tube(vec3(-1.198, 1.87, 0.917 * s), 0.081, 0.087, GLASS);
                }
            }
        }
        "sdf_armored_transport" | "vanguard_storm_transport" => {
            let centre = vec3(-1.08, 1.608, 0.);
            let mut roof = Hull::default();
            roof.armour(
                centre,
                vec3(1.015, 0.199, 1.737),
                Quat::IDENTITY,
                0.068,
                paint,
            );
            roof.panel([-1.08, 1.704, 0.], [0.917, 0.027, 0.109], BONE);
            for s in [-1., 1.] {
                roof.handrail(
                    centre + vec3(-0.025, 0.108, 0.579 * s),
                    Quat::IDENTITY,
                    0.327,
                    STEEL,
                );
                h.panel([-1.126, 1.349, s * 0.837], [0.865, 0.125, 0.065], GUNMETAL);
                h.panel([-1.116, 1.344, s * 0.877], [0.67, 0.066, 0.032], GLASS);
            }
            let panel = roof.0.unwrap();
            if u.id == "vanguard_storm_transport" {
                // The leading hinge lifts both grab rails with the armoured
                // canopy before the rear leaves complete their travel.
                out.add(panel, 0, None, |a| {
                    let t = (a.service / 0.81).clamp(0., 1.);
                    pivot(
                        vec3(-0.573, 1.591, 0.),
                        Quat::from_rotation_z(-0.495 * t * t * (3. - 2. * t)),
                    )
                });
            } else {
                h.0.as_mut().unwrap().merge(&panel).unwrap();
            }
        }
        "sdf_sunflare" => {
            for s in [-1., 1.] {
                let p = vec3(-1.19, 1.254, s * 0.935);
                h.tube(p, 0.851, 0.198, GUNMETAL);
                for dx in [-0.273, 0.273] {
                    h.tube(p + Vec3::X * dx, 0.09, 0.208, paint);
                }
            }
        }
        "sdf_cloudguard" | "vanguard_skyguard" => {
            for s in [-1., 1.] {
                let p = vec3(-1.111, 1.287, s * 0.958);
                h.armour(p, vec3(1.166, 0.528, 0.349), Quat::IDENTITY, 0.054, paint);
                for i in -2..=2 {
                    h.panel(
                        [p.x + i as f32 * 0.157, p.y, 1.129 * s],
                        [0.084, 0.302, 0.042],
                        DARK,
                    );
                }
            }
        }
        _ => (),
    }
}

fn open<const RIGHT: bool, const TRACKS: bool>(a: &Action) -> Transform {
    let sign = if RIGHT { 1. } else { -1. };
    let t = ((a.service - if RIGHT { 0.115 } else { 0. }) / 0.883).clamp(0., 1.);
    let x = if TRACKS { -1.809 } else { -1.668 };
    pivot(
        vec3(x, 0.92, sign * 0.671),
        Quat::from_rotation_y(sign * 1.97 * t * t * (3. - 2. * t)),
    )
}

fn lift<const TRACKS: bool>(a: &Action) -> Transform {
    // Both halves of the Vanguard ramp drop on the same lower hinge.
    let t = ((a.service - 0.09) / 0.91).clamp(0., 1.);
    pivot(
        vec3(if TRACKS { -1.879 } else { -1.738 }, 0.671, 0.),
        Quat::from_rotation_z(1.892 * t * t * (3. - 2. * t)),
    )
}

fn doors(out: &mut Outfit, h: &mut Hull, tracks: bool, vanguard: bool, paint: u32, light: u32) {
    let x = if tracks { -1.809 } else { -1.668 };
    h.panel([x + 0.076, 1.04, 0.], [0.158, 0.849, 1.397], DARK);
    h.panel([x - 0.012, 1.038, 0.], [0.023, 0.711, 1.191], 0x0c1017);
    h.panel([x - 0.024, 1.365, 0.], [0.039, 0.035, 0.831], light);
    for z in [-0.513, 0.513] {
        h.panel([x - 0.029, 1.057, z], [0.076, 0.516, 0.103], GUNMETAL);
        h.panel([x - 0.068, 0.862, z], [0.093, 0.115, 0.17], STEEL);
        h.panel([x - 0.042, 1.225, z], [0.087, 0.062, 0.137], 0xde8f29);
    }
    for s in [-1., 1.] {
        let mut door = Hull::default();
        let p = vec3(x - 0.056, 1.069, 0.337 * s);
        door.plate(
            p + Vec3::X * 0.065,
            vec3(0.047, 0.598, 0.469),
            Quat::IDENTITY,
            GUNMETAL,
        );
        for y in [-0.183, 0., 0.183] {
            door.plate(
                p + vec3(0.093, y, 0.),
                vec3(0.036, 0.069, 0.389),
                Quat::IDENTITY,
                STEEL,
            );
        }
        door.armour(p, vec3(0.116, 0.827, 0.662), Quat::IDENTITY, 0.032, paint);
        door.plate(
            p - Vec3::X * 0.059,
            vec3(0.031, 0.58, 0.491),
            Quat::IDENTITY,
            GUNMETAL,
        );
        door.plate(
            p + vec3(-0.083, -0.063, 0.),
            vec3(0.045, 0.413, 0.428),
            Quat::IDENTITY,
            paint,
        );
        door.panel([x - 0.126, 1.287, 0.337 * s], [0.059, 0.142, 0.417], GLASS);
        door.panel([x - 0.168, 1.319, 0.337 * s], [0.034, 0.029, 0.292], light);
        for y in [0.81, 1.36] {
            h.collar(vec3(x, y, s * 0.666), 0.083, 0.176, STEEL);
        }
        out.add(
            door.0.unwrap(),
            0,
            None,
            match (s > 0., tracks) {
                (_, true) if vanguard => lift::<true>,
                (_, false) if vanguard => lift::<false>,
                (true, true) => open::<true, true>,
                (true, false) => open::<true, false>,
                (false, true) => open::<false, true>,
                _ => open::<false, false>,
            },
        );
    }
}
