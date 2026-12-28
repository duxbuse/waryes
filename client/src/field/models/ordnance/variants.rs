//! Crew, mission furniture and staged mechanisms. Each moving mesh has one
//! pivot. A dismounted carriage keeps its deck still while the shield slews.
use super::*;
use std::f32::consts::PI;

type Motion = fn(&Action) -> Transform;

fn crew<const MS: u16>(a: &Action) -> Transform {
    if a.stow >= 0.89 {
        return Transform::from_scale(Vec3::ZERO);
    }
    let t = (a.age * 1000. / MS as f32).clamp(0., 1.);
    let rock = 0.193 * (t * PI * 2.).sin() * (1. - t);
    let follow = (PI * t).sin().powi(2);
    let lean = rock - 0.35 * a.stow + 0.029 * (a.time * 2.1).sin();
    let turn = if MS > 750 {
        0.47 * follow
    } else {
        -0.146 * follow
    };
    ring(a)
        * Transform::from_xyz(-1.22, 0.605, 0.559)
            .with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_z(lean))
            .with_scale(Vec3::splat(0.752))
}

pub(super) fn operator(u: &UnitType) -> Motion {
    match u.id.as_str() {
        "sdf_field_gun_bombast" => crew::<1200>,
        "sdf_field_gun_heavy_lascannon" => crew::<536>,
        "sdf_light_howitzer" => crew::<918>,
        "vanguard_light_howitzer" => crew::<803>,
        "vanguard_ion_battery" => crew::<672>,
        "sdf_skywatch" => crew::<421>,
        _ => crew::<317>,
    }
}

fn ram<const LONG: bool>(a: &Action) -> Transform {
    let t = ((a.age - 0.141) / if LONG { 0.917 } else { 0.607 }).clamp(0., 1.);
    let feed = (t * PI).sin().powi(2);
    ring(a) * Transform::from_xyz(-0.423 * feed, 0.167 * feed, 0.)
}

fn breech_slide(a: &Action) -> Transform {
    let open = slide_return((a.age - 0.072).max(0.), 0.721);
    ring(a) * Transform::from_xyz(-0.34 * open, 0.039 * open, -0.186 * open)
}

fn vent<const SIDE: i8>(a: &Action) -> Transform {
    let open = slide_return((a.age - 0.042).max(0.), 0.962);
    ring(a) * Transform::from_xyz(-0.164 * open, 0.056 * open, SIDE as f32 * 0.197 * open)
}

fn shroud<const SIDE: i8>(a: &Action) -> Transform {
    let s = SIDE as f32;
    ring(a)
        * hinge(
            vec3(-0.496, 1.51, s * 0.388),
            Quat::from_rotation_x(-s * stroke(a.age, 0.835) * 0.77),
        )
}

pub(super) fn carriage(out: &mut Outfit, u: &UnitType, tracked: bool, paint: u32, light: u32) {
    let mut hull = Hull::default();
    let mut mount = Hull::default();
    let v = u.id.starts_with("vanguard");
    let long = u.id == "sdf_field_gun_bombast";
    let aa = tracked || matches!(u.id.as_str(), "sdf_skywatch" | "vanguard_wingclip");
    let electric = matches!(
        u.id.as_str(),
        "sdf_field_gun_heavy_lascannon" | "vanguard_ion_battery"
    );
    for s in [-1., 1.] {
        let at = |x, y, z: f32| vec3(x, y, s * z);
        if aa {
            let base = if tracked { 1.82 } else { 0.8 };
            if tracked {
                if v {
                    hull.armour(
                        at(-0.262, 1.362, 1.139),
                        vec3(1.713, 0.388, 0.518),
                        Quat::from_rotation_x(0.183 * s),
                        0.079,
                        paint,
                    );
                    for i in -2..=2 {
                        hull.plate(
                            at(-0.267 + 0.227 * i as f32, 1.548, 1.156),
                            vec3(0.103, 0.061, 0.456),
                            Quat::from_rotation_x(0.183 * s),
                            GUNMETAL,
                        );
                    }
                } else {
                    let p = at(-0.845, 1.451, 1.066);
                    hull.collar(p, 0.353, 0.487, GUNMETAL);
                    hull.collar(p + Vec3::Y * 0.244, 0.393, 0.114, paint);
                    hull.collar(p + Vec3::Y * 0.319, 0.207, 0.044, STEEL);
                    hull.handrail(p + Vec3::Y * 0.347, Quat::IDENTITY, 0.23, DARK);
                }
            } else {
                let turn = Quat::from_rotation_x(s * if v { 0.593 } else { 0.127 });
                hull.armour(
                    at(0., 0.641, 1.164),
                    vec3(if v { 1.26 } else { 0.847 }, 0.503, 0.185),
                    turn,
                    0.061,
                    paint,
                );
                hull.plate(at(0., 0.682, 1.273), vec3(0.441, 0.087, 0.053), turn, BONE);
            }
            let p = at(-0.394, base + 0.486, 0.756);
            if v {
                mount.armour(
                    p,
                    vec3(0.692, 0.616, 0.339),
                    Quat::from_rotation_z(-0.26),
                    0.064,
                    paint,
                );
                for i in 0..3 {
                    mount.plate(
                        p + at(0.176 * i as f32 - 0.175, 0., 0.183),
                        vec3(0.063, 0.38, 0.042),
                        Quat::from_rotation_z(-0.26),
                        light,
                    );
                }
            } else {
                mount.tube(p, 0.841, 0.286, GUNMETAL);
                for x in [-0.315, 0.315] {
                    mount.tube(p + Vec3::X * x, 0.095, 0.301, paint);
                }
                mount.tube(p + Vec3::X * 0.426, 0.047, 0.186, STEEL);
            }
            continue;
        }
        if electric {
            // Capacitor banks straddle the axle. Movable cooling leaves
            // ride on the breech, entirely above the fixed wheel fairings.
            for i in 0..if v { 3 } else { 2 } {
                let p = at(0.669 - 0.288 * i as f32, 0.64, 1.178);
                hull.collar(p, 0.148, 0.628, STEEL);
                hull.collar(p + Vec3::Y * 0.276, 0.163, 0.162, paint);
                hull.collar(p + Vec3::Y * 0.366, 0.103, 0.055, light);
                hull.limb(p, at(0.175, 0.547, 0.427), 0.119, 0.121, DARK);
            }
            let mut fins = Hull::default();
            for i in 0..4 {
                let p = at(-0.681 + 0.131 * i as f32, 1.647, 0.436);
                fins.plate(
                    p,
                    vec3(0.081, 0.426, 0.156),
                    Quat::from_rotation_x(s * 0.316),
                    if i % 2 == 0 { STEEL } else { paint },
                );
            }
            out.add(
                fins.0.unwrap(),
                0,
                None,
                match (v, s < 0.) {
                    (true, true) => vent::<-1>,
                    (true, false) => vent::<1>,
                    (false, true) => shroud::<-1>,
                    (false, false) => shroud::<1>,
                },
            );
            let p = at(0.369, 1.948, 0.69);
            mount.armour(
                p,
                vec3(0.226, if v { 0.632 } else { 0.341 }, 0.29),
                Quat::from_rotation_z(0.21),
                0.062,
                GUNMETAL,
            );
            mount.tube(p + Vec3::X * 0.114, 0.057, 0.093, light);
        } else if long {
            hull.limb(
                at(0.03, 0.614, 0.76),
                at(0.86, 0.197, 1.246),
                0.179,
                0.194,
                STEEL,
            );
            hull.armour(
                at(0.859, 0.102, 1.249),
                vec3(0.533, 0.204, 0.482),
                Quat::IDENTITY,
                0.061,
                GUNMETAL,
            );
            hull.collar(at(0.859, 0.267, 1.249), 0.118, 0.299, paint);
            let rot = Quat::from_rotation_y(0.371 * s) * Quat::from_rotation_z(0.211);
            mount.armour(
                at(0.204, 1.474, 1.148),
                vec3(0.142, 0.866, 0.397),
                rot,
                0.039,
                GUNMETAL,
            );
            mount.plate(
                at(0.291, 1.471, 1.118),
                vec3(0.055, 0.699, 0.294),
                rot,
                paint,
            );
        } else if v {
            hull.armour(
                at(0.196, 0.627, 1.072),
                vec3(1.171, 0.428, 0.457),
                Quat::from_rotation_z(-0.297),
                0.089,
                paint,
            );
            let q = Quat::from_rotation_y(s * 0.392) * Quat::from_rotation_z(0.192);
            mount.armour(
                at(0.312, 1.94, 0.621),
                vec3(0.244, 0.261, 1.048),
                q,
                0.071,
                STEEL,
            );
            mount.plate(at(0.437, 1.979, 0.568), vec3(0.041, 0.073, 0.834), q, BONE);
        } else {
            hull.armour(
                at(0.115, 0.791, 1.179),
                vec3(0.934, 0.305, 0.255),
                Quat::IDENTITY,
                0.047,
                GUNMETAL,
            );
            for i in 0..4 {
                let p = at(-0.152 + 0.179 * i as f32, 0.873, 1.189);
                hull.collar(p, 0.079, 0.496, 0xc08b4b);
                hull.collar(p + Vec3::Y * 0.262, 0.067, 0.129, paint);
            }
            mount.tube(at(0.628, 1.697, 0.713), 0.271, 0.106, STEEL);
            mount.tube(at(0.772, 1.697, 0.713), 0.053, 0.084, GLASS);
        }
    }
    if !aa && !electric {
        let mut tray = Hull::default();
        tray.armour(
            vec3(-0.998, 1.389, 0.),
            vec3(0.456, 0.241, 0.379),
            Quat::IDENTITY,
            0.061,
            paint,
        );
        tray.tube(vec3(-0.794, 1.541, 0.), 0.451, 0.103, 0xc48d51);
        tray.tube(vec3(-1.05, 1.543, 0.), 0.092, 0.117, STEEL);
        out.add(
            tray.0.unwrap(),
            0,
            None,
            if v {
                breech_slide
            } else if long {
                ram::<true>
            } else {
                ram::<false>
            },
        );
    }
    out.parts.body.merge(&hull.0.unwrap()).unwrap();
    out.parts
        .mount
        .as_mut()
        .unwrap()
        .merge(&mount.0.unwrap())
        .unwrap();
}

pub(super) fn beam<const N: usize>(a: &Action) -> Transform {
    tube_pose(
        a,
        0.106,
        if a.index == N { 0.122 } else { 0. },
        vec3(0.096, 1.41, 0.),
    )
}

fn track<const PULSE: bool, const HIGH: bool>(a: &Action) -> Transform {
    let t = a.time * if PULSE { 2.134 } else { 1.277 };
    let theta = if a.aimed {
        (a.yaw - a.turret).sin()
    } else {
        t.sin() * if HIGH { 1.39 } else { 0.943 }
    };
    let pitch = if a.aimed {
        a.pitch.clamp(0., 0.67)
    } else {
        0.115 * (1.65 * t).sin()
    };
    ring(a)
        * hinge(
            vec3(-0.254, if HIGH { 2.864 } else { 1.844 }, 0.),
            Quat::from_rotation_y(-theta) * Quat::from_rotation_z(pitch),
        )
}
pub(super) fn sight(
    out: &mut Outfit,
    mut h: Hull,
    u: &UnitType,
    base: f32,
    paint: u32,
    light: u32,
) {
    let high = base > 1.;
    let pulse = u.id.starts_with("vanguard");
    let p = vec3(-0.29, base + 1.289, 0.);
    if pulse {
        h.collar(p, 0.167, 0.279, DARK);
        let q = Quat::from_rotation_z(0.238);
        h.armour(
            p + Vec3::Y * 0.179,
            vec3(0.171, 0.436, 1.132),
            q,
            0.057,
            paint,
        );
        for i in -3..=3 {
            h.plate(
                p + vec3(0.087, 0.212, 0.144 * i as f32),
                vec3(0.026, 0.266, 0.089),
                q,
                if i % 2 == 0 { GLASS } else { light },
            );
        }
    } else if high {
        h.collar(p, 0.215, 0.216, GUNMETAL);
        h.collar(p + Vec3::Y * 0.104, 0.237, 0.051, BONE);
    }
    out.add(
        h.0.unwrap(),
        0,
        None,
        match (pulse, high) {
            (true, true) => track::<true, true>,
            (true, false) => track::<true, false>,
            (false, true) => track::<false, true>,
            (false, false) => track::<false, false>,
        },
    );
}

pub(super) fn outriggers(out: &mut Outfit, u: &UnitType, paint: u32, light: u32) {
    let mut h = Hull::default();
    let mut feet = Hull::default();
    for s in [-1., 1.] {
        let at = |x, y, z: f32| vec3(x, y, z * s);
        let x = match u.id.as_str() {
            "sdf_vortex_missile" => {
                for x in [-1.268, -0.891, 0.832, 1.209] {
                    let p = at(x, 1.399, 1.397);
                    h.collar(p, 0.179, 0.444, STEEL);
                    h.collar(p + Vec3::Y * 0.231, 0.156, 0.064, light);
                    h.collar(p + Vec3::Y * 0.303, 0.162, 0.086, paint);
                }
                0.
            }
            "sdf_barrage_launcher" => {
                for z in [1.238, 1.539] {
                    let p = at(-0.703, 1.371, z);
                    h.tube(p, 1.491, 0.149, GUNMETAL);
                    for x in [-0.577, 0.557] {
                        h.tube(p + Vec3::X * x, 0.135, 0.164, paint);
                    }
                    h.tube(p + Vec3::X * 0.743, 0.086, 0.118, STEEL);
                }
                0.86
            }
            "sdf_tremor_cannon" => {
                let p = at(0.744, 1.327, 1.428);
                h.armour(p, vec3(1.249, 0.245, 0.472), Quat::IDENTITY, 0.047, DARK);
                for i in -2..=2 {
                    let c = p + Vec3::X * 0.236 * i as f32;
                    h.collar(c, 0.103, 0.38, 0xb98b58);
                    h.collar(c + Vec3::Y * 0.196, 0.084, 0.132, paint);
                }
                -1.352
            }
            _ => {
                for x in [-1.276, -0.439, 0.398, 1.235] {
                    let q = Quat::from_rotation_x(0.373 * s);
                    h.armour(
                        at(x, 1.208, 1.698),
                        vec3(0.801, 0.582, 0.212),
                        q,
                        0.068,
                        paint,
                    );
                    h.plate(at(x, 1.298, 1.842), vec3(0.547, 0.063, 0.039), q, BONE);
                }
                -0.693
            }
        };
        let p = at(x, 0.841, 1.89);
        h.limb(p, at(x, 1.054, 1.455), 0.283, 0.281, STEEL);
        h.collar(p, 0.194, 0.749, paint);
        h.collar(p + Vec3::Y * 0.357, 0.216, 0.118, DARK);
        h.collar(p + Vec3::Y * 0.443, 0.12, 0.084, STEEL);
        feet.collar(p - Vec3::Y * 0.485, 0.124, 0.584, STEEL);
        feet.armour(
            p - Vec3::Y * 0.757,
            vec3(0.598, 0.165, 0.438),
            Quat::IDENTITY,
            0.061,
            GUNMETAL,
        );
    }
    out.parts.body.merge(&h.0.unwrap()).unwrap();
    let stance: Motion = if u.id.starts_with("vanguard_") {
        |a| {
            Transform::from_xyz(
                0.,
                0.382 * a.stow.max(a.speed.abs()).sqrt() + 0.057 * slide_return(a.age, 0.456),
                0.,
            )
        }
    } else {
        |a| {
            Transform::from_xyz(
                0.,
                0.315 * a.stow.max(a.speed.abs()) + 0.049 * stroke(a.age, 0.78),
                0.,
            )
        }
    };
    out.add(feet.0.unwrap(), 0, None, stance);
}

pub(super) fn rack(a: &Action) -> Transform {
    ring(a)
        * hinge(
            Vec3::Y * 2.45,
            Quat::from_rotation_z(
                -a.stow * 0.177 + 0.108 * stroke(a.age, 0.513)
                    - 0.023 * stroke((a.age - 0.128).max(0.), 0.489),
            ),
        )
}

fn cell<const N: usize>(a: &Action) -> Transform {
    let delay = if a.index == N {
        (1. - (a.age - 0.71) * 4.).clamp(0., 1.)
    } else {
        0.
    };
    // Retract behind the dark aperture without moving the firing origin.
    let center = vec3(0.028, 2.45, if N & 1 == 0 { -0.612 } else { 0.612 });
    let top = vec3(
        1.548,
        if N & 2 == 0 { -0.172 } else { 0.172 },
        if N & 4 == 0 { -0.225 } else { 0.225 },
    );
    let turn = Quat::from_rotation_z(0.204);
    let stow = if a.load == 0. { 1. } else { delay };
    rack(a)
        * Transform::from_translation(center + turn * top).with_rotation(turn)
        * Transform::from_scale(Vec3::new(
            1.,
            (1. - stow).max(0.001),
            (1. - stow).max(0.001),
        ))
}

pub(super) fn rockets(out: &mut Outfit, light: u32) {
    for motion in [
        cell::<0>, cell::<1>, cell::<2>, cell::<3>, cell::<4>, cell::<5>, cell::<6>, cell::<7>,
    ] {
        let mut nose = Hull::default();
        nose.tube(-Vec3::X * 0.048, 0.065, 0.098, STEEL);
        nose.tube(-Vec3::X * 0.019, 0.038, 0.067, light);
        out.add(nose.0.unwrap(), 0, Some(Vec3::ZERO), motion);
    }
}

pub(super) fn rail(a: &Action) -> Transform {
    let pitch = 0.226 + 0.14 * stroke(a.age, 1.47) - 0.043 * stroke((a.age - 0.336).max(0.), 1.196);
    tube_pose(a, pitch, 0.105, vec3(0., 2.612, 0.))
}

pub(super) fn warhead(out: &mut Outfit, end: Vec3, paint: u32, light: u32) {
    let mut nose = Hull::default();
    nose.tube(end - Vec3::X * 0.056, 0.391, 0.347, paint);
    nose.tube(end + Vec3::X * 0.071, 0.084, 0.351, BONE);
    nose.add(
        Cone::new(0.313, 0.474).mesh().resolution(12).build(),
        Transform::from_translation(end + Vec3::X * 0.358)
            .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
        STEEL,
    );
    nose.tube(end + Vec3::X * 0.516, 0.066, 0.074, light);
    out.add(nose.0.unwrap(), 0, None, |a| {
        if a.load == 0. || a.age < 1.17 {
            return Transform::from_scale(Vec3::ZERO);
        }
        rail(a) * Transform::from_xyz(-1.014 * (1. - (a.age - 1.17) * 1.52).max(0.), 0., 0.)
    });
}

fn focus<const N: usize>(a: &Action) -> Transform {
    let t = stroke((a.age - (N % 2) as f32 * 0.087).max(0.), 1.18);
    let angle = a.time * 0.66 + N as f32 * PI / 4. + 0.223 * a.kick;
    Transform::from_xyz(0., 0.191 * stroke(a.age, 0.94), 0.)
        .with_rotation(Quat::from_rotation_y(angle))
        * hinge(vec3(0.57, 1.64, 0.), Quat::from_rotation_z(0.657 * t))
}

pub(super) fn petal(i: usize) -> Motion {
    [
        focus::<0>, focus::<1>, focus::<2>, focus::<3>, focus::<4>, focus::<5>, focus::<6>,
        focus::<7>,
    ][i]
}
