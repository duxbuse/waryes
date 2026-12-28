//! Mission fittings keep the original compressor, exhaust and rotor positions.
//! Coordinates below are airframe-local, with +X pointing out of the nose.
use super::*;
use isle_rules::Projectile;

pub(super) fn has_cabin(u: &UnitType) -> bool {
    u.capacity != 0 || u.supply_capacity != 0
}

pub(super) fn span(u: &UnitType) -> f32 {
    jet::wing(Some(u)).span
}

pub(super) fn equip(
    out: &mut Outfit,
    u: &UnitType,
    paint: u32,
    light: u32,
    vanguard: bool,
    team_light: u32,
) {
    let mut hull = Hull::default();
    hull.panel(
        if u.helicopter {
            [-2.502, 1.323, 0.]
        } else {
            [-2.033, 1.055, 0.]
        },
        [0.076, 0.038, 0.145],
        team_light,
    );
    if u.helicopter {
        lift::systems(out, &mut hull, u, paint, light, vanguard);
        if has_cabin(u) {
            cabin(out, &mut hull, u, paint, light, vanguard);
        } else {
            equipment(out, &mut hull, u, paint, light);
        }
    } else {
        wings(out, &mut hull, u, paint, light);
        jet::controls(out, u, light);
    }
    for (slot, weapon) in u.weapons.iter().enumerate() {
        // A single launch controller feeds a pair of rails. With additional
        // launchers use the catalogue count, alternating left and right.
        let flight = Projectile::direct(&weapon.id);
        let count = match flight {
            Projectile::Missile | Projectile::Rocket => weapon.count.max(2),
            // The Skyfortress payload hangs across a pair of wing cradles.
            Projectile::Bomb if weapon.id == "sdf_heavy_bomb_payload" => 2,
            _ => weapon.count,
        } as usize;
        for i in 0..count {
            let station = Station {
                slot,
                i,
                count,
                vanguard,
            };
            match flight {
                Projectile::Bomb => station.bomb(out, &mut hull, u),
                Projectile::Rocket => station.pod(out, &mut hull, paint, u),
                Projectile::Missile if weapon.id == "vanguard_skyhammer_missile" => {
                    station.pod(out, &mut hull, STEEL, u)
                }
                Projectile::Missile => station.missile(out, &mut hull, u, &weapon.id),
                _ => station.gun(out, &mut hull, u, &weapon.id, paint, light),
            }
        }
    }
    if let Some(mesh) = hull.0 {
        out.parts.body.merge(&mesh).unwrap();
    }
}

fn elevator<const SIDE: i32>(a: &Action) -> Transform {
    let angle = 0.28 * SIDE as f32 * a.bank + 0.06 * a.kick;
    hinge(vec3(-1.44, 1.06, 0.), Quat::from_rotation_z(angle))
}

fn wings(out: &mut Outfit, hull: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    let heavy = span(u) > 3.;
    let vanguard = u.id.starts_with("vanguard_");
    for side in [-1., 1.] {
        let mut vane = Hull::default();
        tailplane(&mut vane, side, if heavy { 2.26 } else { 1.73 });
        out.add(
            vane.0.unwrap(),
            0,
            None,
            if side < 0. {
                elevator::<-1>
            } else {
                elevator::<1>
            },
        );
        // The Talon family carries swept foreplanes. The Star has a longer
        // cranked leading edge, while the Titan's foreplanes are stub wings.
        let sweep = jet::wing(Some(u)).at(span(u));
        if vanguard {
            let reach = match u.id.as_str() {
                "vanguard_star_fighter" => 1.61,
                "vanguard_talon_strike" => 1.36,
                _ if heavy => 1.21,
                _ => 1.04,
            };
            let mut control = Hull::default();
            striped(
                &mut control,
                [0.22, 0.83, 1.59, 0.061],
                [reach, 0.58, 0.71, 0.018],
                |v| vec3(v.y, 1.1 + 0.127 * v.x + side * v.z, side * v.x),
                &[(0.6, paint), (0.745, BONE), (1., GUNMETAL)],
            );
            out.add(
                control.0.unwrap(),
                0,
                None,
                if side < 0. {
                    jet::foreplane::<-1>
                } else {
                    jet::foreplane::<1>
                },
            );
        }
        if heavy {
            if vanguard {
                // The Titan carries canted end plates, below its fin tops.
                striped(
                    hull,
                    [0., -1.45, -0.641, 0.084],
                    [0.58, -1.57, -1.239, 0.029],
                    |p| {
                        vec3(
                            p.y + sweep,
                            1.05 + p.x * 0.79 + side * p.z * 0.61,
                            side * (span(u) + 0.61 * p.x) - 0.79 * p.z,
                        )
                    },
                    &[(0.58, paint), (0.71, BONE), (1., GUNMETAL)],
                );
            } else {
                // A dorsal mission fairing over each Skyfortress nacelle.
                skin(
                    hull,
                    &[
                        [-1.42, 1.27, 1.446, 0.135],
                        [-0.81, 1.32, 1.692, 0.238],
                        [0.062, 1.301, 1.691, 0.215],
                        [0.39, 1.26, 1.496, 0.145],
                    ],
                    |p| p + Vec3::Z * 0.881 * side,
                    paint,
                );
                hull.panel(
                    [-0.292, 1.681, 0.881 * side],
                    [0.684, 0.074, 0.231],
                    GUNMETAL,
                );
                for i in 0..4 {
                    hull.panel(
                        [-0.534 + i as f32 * 0.154, 1.717, 0.881 * side],
                        [0.075, 0.048, 0.215],
                        STEEL,
                    );
                }
            }
            // Broad forward chines tie the double-width wing to the fuselage.
            striped(
                hull,
                [1.06, -0.65, 0.35, 0.092],
                [2.82, -0.87, -0.42, 0.042],
                |v| {
                    vec3(
                        v.y + jet::wing(Some(u)).at(v.x),
                        1.018 + side * v.z,
                        side * v.x,
                    )
                },
                &[
                    (0.52, GUNMETAL),
                    (0.60, if vanguard { paint } else { BONE }),
                    (1., paint),
                ],
            );
            let z = 1.66 * side;
            skin(
                hull,
                &[
                    [-1.4, 1.07, 1.19, 0.09],
                    [-0.6, 1.015, 1.39, 0.22],
                    [0.02, 1.045, 1.31, 0.159],
                    [0.47, 1.113, 1.24, 0.074],
                ],
                |p| p + Vec3::Z * z,
                paint,
            );
            hull.tube(vec3(0.47, 1.177, z), 0.04, 0.069, DARK);
            hull.tube(vec3(0.5, 1.177, z), 0.038, 0.042, light);
            for i in 0..4 {
                hull.plate(
                    vec3(-0.52 + 0.118 * i as f32, 1.392 - 0.015 * i as f32, z),
                    vec3(0.06, 0.048, 0.24),
                    Quat::from_rotation_z(-0.13),
                    STEEL,
                );
            }
        }
        // Painted, upturned fences identify an ace even without its counter.
        if u.id.ends_with("_ace") {
            striped(
                hull,
                [0., -1.33, -0.65, 0.046],
                [0.47, -1.55, -1.18, 0.014],
                |v| vec3(v.y + sweep, 1.06 + v.x, side * (span(u) + 0.37 * v.x) - v.z),
                &[
                    (0.49, paint),
                    (0.63, BONE),
                    (0.78, paint),
                    (0.94, BONE),
                    (1., GUNMETAL),
                ],
            );
        }
        if u.id.contains("interceptor") {
            let z = span(u) * side;
            hull.tube(vec3(-0.564 + sweep, 1.06, z), 0.53, 0.067, STEEL);
            hull.tube(vec3(-0.217 + sweep, 1.06, z), 0.24, 0.026, DARK);
            hull.tube(vec3(-0.09 + sweep, 1.06, z), 0.056, 0.031, light);
        }
    }
    if heavy {
        skin(
            hull,
            &[
                [-1.73, 0.75, 1.16, 0.31],
                [-0.86, 0.53, 1.43, 0.623],
                [0.35, 0.61, 1.31, 0.595],
                [1.69, 0.78, 1.14, 0.365],
                [2.29, 0.895, 1.05, 0.18],
            ],
            |p| p,
            paint,
        );
        hull.collar(vec3(-0.424, 1.47, 0.), 0.28, 0.10, GUNMETAL);
        hull.radiator(vec3(-0.424, 1.55, 0.), 0.233);
    }
}

// Travel aft along the upper rail as the skids settle. Move slightly
// outboard at the same time to clear the cabin's rear windows.
fn door<const SIDE: i32, const VANGUARD: bool>(a: &Action) -> Transform {
    let open = ((a.land - 0.65) / 0.35).clamp(0., 1.).max(a.service);
    if VANGUARD {
        // First clear the seal, slide the panel aft, then nest it against
        // the rear glazing. Endpoints and boarding time are unchanged.
        let slide = ((open - 0.13) / 0.87).clamp(0., 1.);
        let t = slide * slide * (3. - 2. * slide);
        return Transform::from_xyz(
            -0.59 * t,
            0.057 * t,
            SIDE as f32 * (0.117 * (open / 0.16).min(1.) - 0.063 * t),
        );
    }
    let t = open * open * (3. - 2. * open);
    Transform::from_xyz(-0.53 * t, 0., SIDE as f32 * 0.054 * t)
}

fn cabin(out: &mut Outfit, hull: &mut Hull, u: &UnitType, paint: u32, light: u32, vanguard: bool) {
    let freight = u.supply_capacity > 0;
    let width = match u.supply_capacity {
        0 if !vanguard => 0.67,
        0 => 0.578,
        1..=500 => 0.64,
        501..=999 => 0.85,
        _ => 1.03,
    };
    let tail = if freight { -1.57 } else { -1.35 };
    skin(
        hull,
        &[
            [tail, 0.52, 1.02, width * 0.63],
            [-1.08, 0.29, 1.068, width],
            [0.14, 0.31, 1.025, width],
            [0.47, 0.425, 0.901, 0.35],
        ],
        |p| p,
        paint,
    );
    for side in [-1., 1.] {
        let z = side * width;
        let mut slider = Hull::default();
        hull.panel([-0.39, 0.657, z], [1.34, 0.57, 0.07], GUNMETAL);
        hull.panel([-0.198, 0.64, z + side * 0.035], [0.61, 0.52, 0.048], DARK);
        hull.panel(
            [-0.376, 0.972, z + side * 0.065],
            [1.39, 0.053, 0.083],
            STEEL,
        );
        slider.panel(
            [-0.191, 0.65, z + side * 0.081],
            [0.705, 0.558, 0.066],
            paint,
        );
        slider.panel(
            [-0.149, 0.742, z + side * 0.117],
            [0.428, 0.22, 0.042],
            if freight { GUNMETAL } else { GLASS },
        );
        slider.panel([0.046, 0.523, z + side * 0.12], [0.105, 0.045, 0.04], light);
        for i in 0..3 {
            slider.panel(
                [-0.411 + 0.099 * i as f32, 0.499, z + side * 0.12],
                [0.042, 0.14, 0.041],
                STEEL,
            );
        }
        // A ribbed inner bulkhead and amber guide stripes are revealed as
        // the door uncovers its dark recess. The rail remains above them.
        for x in [-0.47, 0.07] {
            hull.panel([x, 0.634, z + 0.058 * side], [0.037, 0.476, 0.028], STEEL);
            for i in 0..3 {
                hull.plate(
                    vec3(x, 0.507 + 0.108 * i as f32, z + 0.071 * side),
                    vec3(0.041, 0.049, 0.01),
                    Quat::from_rotation_z(0.28),
                    0xe59c2c,
                );
            }
        }
        for x in [-0.351, -0.198, -0.045] {
            hull.panel(
                [x, 0.621, z + side * 0.061],
                [0.101, 0.235, 0.022],
                GUNMETAL,
            );
            hull.panel([x, 0.59, z + side * 0.072], [0.106, 0.026, 0.015], STEEL);
        }
        if vanguard {
            slider.prism(
                [
                    [-0.483, z + side * 0.093],
                    [-0.031, z + side * 0.133],
                    [0.112, z + side * 0.191],
                    [-0.391, z + side * 0.177],
                ],
                0.406,
                0.525,
                GUNMETAL,
            );
            slider.insignia(
                vec3(-0.241, 0.471, z + side * 0.184),
                Quat::from_rotation_x(side * FRAC_PI_2),
                0.255,
                0.109,
                true,
            );
        } else {
            for x in [-0.468, 0.094] {
                slider.panel([x, 0.752, z + side * 0.119], [0.055, 0.231, 0.055], STEEL);
            }
            hull.insignia(
                vec3(-0.793, 0.565, z + side * 0.047),
                Quat::from_rotation_x(side * FRAC_PI_2),
                0.398,
                0.134,
                false,
            );
        }
        if freight {
            for (w, h) in [(0.315, 0.066), (0.065, 0.159)] {
                slider.panel(
                    [-0.15, 0.754, z + side * (0.14 + 0.03 * h)],
                    [w, h, 0.024],
                    BONE,
                );
            }
            // Leave space above the tie-downs for the open cargo doors.
            let z = side * (width + 0.131);
            let count = match u.supply_capacity {
                1..=500 => 1,
                501..=999 => 2,
                _ => 3,
            };
            let len = 0.356 * count as f32;
            hull.panel(
                [-1.218 + len * 0.5, 0.325, z - side * 0.198],
                [len + 0.035, 0.076, 0.299],
                STEEL,
            );
            for n in 0..count {
                let x = -1.041 + n as f32 * 0.356;
                let mut crate_body = Hull::default();
                crate_body.panel([x, 0.225, z - side * 0.253], [0.119, 0.099, 0.42], STEEL);
                crate_body.panel([x, 0.213, z], [0.335, 0.284, 0.506], DARK);
                crate_body.panel([x, 0.213, z + side * 0.136], [0.285, 0.242, 0.309], paint);
                crate_body.panel([x, 0.213, z + side * 0.14], [0.062, 0.293, 0.339], STEEL);
                crate_body.panel([x, 0.244, z + side * 0.315], [0.099, 0.068, 0.04], DARK);
                out.add(
                    crate_body.0.unwrap(),
                    0,
                    None,
                    lift::cargo_motion(n, count, side, vanguard),
                );
            }
        } else {
            hull.panel(
                [-0.799, 0.73, z + side * 0.046],
                [0.308, 0.217, 0.054],
                GLASS,
            );
            for i in 0..4 {
                hull.panel(
                    [-0.427 + i as f32 * 0.135, 0.443, z + side * 0.056],
                    [0.097, 0.037, 0.011],
                    STEEL,
                );
            }
            hull.panel(
                [-0.188, 0.844, z + side * 0.056],
                [0.426, 0.031, 0.012],
                light,
            );
        }
        out.add(
            slider.0.unwrap(),
            0,
            None,
            match (side < 0., vanguard) {
                (true, true) => door::<-1, true>,
                (false, true) => door::<1, true>,
                (true, false) => door::<-1, false>,
                (false, false) => door::<1, false>,
            },
        );
    }
}

fn sweep<const COMMAND: bool, const VANGUARD: bool>(a: &Action) -> Transform {
    let p = vec3(-1.69, 1.26, 0.);
    // Command receivers rotate continuously. The Raven does a sector
    // search and stabilises the antenna against bank while tracking.
    let yaw = match (COMMAND, VANGUARD) {
        (true, true) => -1.87 * a.time,
        (true, false) => 1.4 * a.time,
        (false, true) if a.aimed => -a.yaw,
        (false, true) => 1.36 * (2.26 * a.time).sin(),
        (false, false) => 2.53 * a.time,
    };
    let roll = if VANGUARD { -0.7 * a.bank } else { 0. };
    hinge(p, Quat::from_rotation_x(roll) * Quat::from_rotation_y(yaw))
}

fn equipment(out: &mut Outfit, hull: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    let aa = matches!(u.id.as_str(), "sdf_falcon_aa" | "vanguard_raven_aa");
    if u.commander || aa {
        hull.collar(vec3(-1.69, 1.271, 0.), 0.089, 0.32, STEEL);
        let mut receiver = Hull::default();
        let centre = vec3(-1.69, 1.432, 0.);
        receiver.armour(
            centre,
            vec3(0.184, 0.217, 0.823),
            Quat::IDENTITY,
            0.034,
            DARK,
        );
        for i in -2..=2 {
            receiver.panel(
                [-1.586, 1.448, 0.138 * i as f32],
                [0.035, 0.142, 0.10],
                if i == 0 { light } else { STEEL },
            );
        }
        out.add(
            receiver.0.unwrap(),
            0,
            None,
            match (u.commander, u.id.starts_with("vanguard_")) {
                (true, true) => sweep::<true, true>,
                (true, false) => sweep::<true, false>,
                (false, true) => sweep::<false, true>,
                (false, false) => sweep::<false, false>,
            },
        );
    }
    for side in [-1., 1.] {
        let z = 1.19 * side;
        if u.commander {
            hull.armour(
                vec3(-0.29, 0.834, z),
                vec3(0.635, 0.22, 0.231),
                Quat::IDENTITY,
                0.05,
                GUNMETAL,
            );
            hull.limb(
                vec3(-0.47, 0.88, z),
                vec3(-0.744, 1.576, z),
                0.043,
                0.045,
                STEEL,
            );
            hull.panel([-0.742, 1.575, z], [0.069, 0.097, 0.062], light);
            striped(
                hull,
                [0., -0.58, -0.052, 0.065],
                [0.465, -0.697, -0.424, 0.037],
                |v| vec3(v.y, 0.894 + v.x, z - v.z),
                &[(0.27, GUNMETAL), (0.62, paint), (0.81, BONE), (1., STEEL)],
            );
            for i in 0..3 {
                hull.panel(
                    [-0.283 - 0.115 * i as f32, 0.819, z + side * 0.117],
                    [0.058, 0.127, 0.035],
                    if i == 0 { light } else { STEEL },
                );
            }
        }
        if u.commander {
            hull.tube(vec3(-0.18, 0.659, z), 0.85, 0.131, GUNMETAL);
            hull.tube(vec3(0.216, 0.659, z), 0.083, 0.142, STEEL);
            hull.tube(vec3(0.27, 0.659, z), 0.041, 0.094, GLASS);
        }
    }
}

// Rack ordering alternates port and starboard from the inboard rail out.
// A centreline station comes last on triple mounts.
struct Station {
    slot: usize,
    i: usize,
    count: usize,
    vanguard: bool,
}

type Motion = fn(&Action) -> Transform;

/// Empty the selected hanger immediately. Once the reserves run out,
/// keep only the next rounds in the port/starboard firing sequence.
fn release<const I: usize, const RAILS: usize, const AMMO: u32>(a: &Action) -> Transform {
    let position = (I + RAILS - 1 - a.index % RAILS) % RAILS;
    let rounds = (a.load * AMMO as f32).round() as usize;
    if position >= rounds || (a.index == I && a.age < 0.84) {
        return Transform::from_scale(Vec3::ZERO);
    }
    let reload = if a.index == I {
        (1. - a.age).clamp(0., 0.16)
    } else {
        0.
    };
    Transform::from_xyz(0., reload, 0.)
}

const CRADLE: f32 = 2.423;
const LIP: f32 = 0.297;

fn leaf<const I: usize, const SIDE: i32, const VANGUARD: bool>(a: &Action) -> Transform {
    if a.index != I || a.age >= 0.89 {
        return Transform::IDENTITY;
    }
    // The tip of the bomb stays exposed beneath the split fairing.
    // Snap wide on release, pause clear, then ease back before reload.
    let t = (a.age / 0.063)
        .clamp(0., 1.)
        .min(((0.89 - a.age) / 0.47).clamp(0., 1.));
    let side = SIDE as f32;
    let z = if I == 0 { -CRADLE } else { CRADLE };
    let mut pose = hinge(
        vec3(0., 0.927, z + side * LIP),
        Quat::from_rotation_x(-side * 1.35 * t * t * (3. - 2. * t)),
    );
    if VANGUARD {
        pose.translation += vec3(-0.221, 0.054, 0.116 * side) * t;
    }
    pose
}

fn shoe<const I: usize, const VANGUARD: bool>(a: &Action) -> Transform {
    if a.index != I {
        return Transform::IDENTITY;
    }
    if VANGUARD {
        let return_slide = ((0.62 - a.age) / 0.26).clamp(0., 1.);
        let t = (a.age / 0.087).clamp(0., 1.) * return_slide;
        Transform::from_xyz(-0.183 * t, 0.077 * t, 0.)
    } else {
        Transform::from_xyz(0., -0.109 * stroke(a.age, 0.62), 0.)
    }
}

fn impulse<const I: usize, const BEAM: bool>(a: &Action) -> Transform {
    if a.index != I {
        return Transform::IDENTITY;
    }
    // The emitter telescopes forward and vents. A kinetic gun rides aft.
    let dx = if BEAM {
        0.098 * stroke(a.age, 0.48)
    } else {
        -0.145 * stroke(a.age, 0.32)
    };
    Transform::from_xyz(dx, 0., 0.)
}

fn drum<const I: usize>(a: &Action) -> Transform {
    if a.index != I || a.age >= 0.44 {
        return Transform::IDENTITY;
    }
    let t = (a.age / 0.44).clamp(0., 1.);
    let angle = std::f32::consts::TAU * (1. - t).powi(2) / 6.;
    let axis = match I {
        0 => vec3(0., 0.68, -1.55),
        1 => vec3(0., 0.68, 1.55),
        _ => vec3(0., 0.47, 0.),
    };
    Transform::from_xyz(-0.097 * stroke(a.age, 0.41), 0., 0.)
        * hinge(axis, Quat::from_rotation_x(angle))
}

fn traverse(a: &Action) -> Transform {
    let pivot = vec3(1.481, 0.217, 0.);
    let rot = Quat::from_rotation_y(-a.yaw) * Quat::from_rotation_z(a.pitch.clamp(-0.157, 0.19));
    let mut t = hinge(pivot, rot);
    t.translation -= rot * Vec3::X * a.kick * 0.081;
    t
}

fn gatling<const SIDE: i32>(a: &Action) -> Transform {
    let (centre, carriage) = match SIDE {
        0 => (vec3(0., 0.217, 0.), traverse(a)),
        2 => (vec3(0., 0.705, 0.), impulse::<0, false>(a)),
        -1 if a.index == 0 => (vec3(0., 0.526, -1.113), impulse::<0, false>(a)),
        1 if a.index == 1 => (vec3(0., 0.526, 1.113), impulse::<1, false>(a)),
        _ => return Transform::IDENTITY,
    };
    carriage * hinge(centre, Quat::from_rotation_x(spool(a.age)))
}

impl Station {
    fn offset(&self, inner: f32, step: f32) -> f32 {
        if self.count % 2 == 1 && self.i + 1 == self.count {
            return 0.;
        }
        let side = if self.i.is_multiple_of(2) { -1. } else { 1. };
        side * (inner + step * (self.i / 2) as f32)
    }

    fn store(&self, out: &mut Outfit, u: &UnitType, mesh: Hull, tip: Vec3, latch: Vec3) {
        fn rack<const N: usize, const ROUNDS: u32>(i: usize) -> Motion {
            [
                release::<0, N, ROUNDS>,
                release::<1, N, ROUNDS>,
                release::<2, N, ROUNDS>,
                release::<3, N, ROUNDS>,
                release::<4, N, ROUNDS>,
                release::<5, N, ROUNDS>,
                release::<6, N, ROUNDS>,
                release::<7, N, ROUNDS>,
            ][i]
        }
        let motion = match (self.count, u.weapons[self.slot].ammo) {
            (2, 4) => rack::<2, 4>(self.i),
            (2, 6) => rack::<2, 6>(self.i),
            (2, 8) => rack::<2, 8>(self.i),
            (4, _) => rack::<4, 10>(self.i),
            (8, _) => rack::<8, 10>(self.i),
            _ => rack::<2, 10>(self.i),
        };
        // A pair of ejector shoes travels with the release piston. The
        // empty mount remains visible from the ground after the pass.
        let mut jaws = Hull::default();
        for x in [-0.219, 0.219] {
            let r = latch + Vec3::X * x;
            jaws.panel(r.into(), [0.096, 0.055, 0.169], STEEL);
            jaws.panel((r + Vec3::Y * 0.07).into(), [0.041, 0.125, 0.121], DARK);
            for side in [-1., 1.] {
                jaws.plate(
                    r + vec3(0., -0.029, 0.081 * side),
                    vec3(0.095, 0.11, 0.034),
                    Quat::from_rotation_x(-0.54 * side),
                    STEEL,
                );
            }
        }
        fn shoe_at<const V: bool>(i: usize) -> Motion {
            [
                shoe::<0, V>,
                shoe::<1, V>,
                shoe::<2, V>,
                shoe::<3, V>,
                shoe::<4, V>,
                shoe::<5, V>,
                shoe::<6, V>,
                shoe::<7, V>,
            ][i]
        }
        let motion_shoe = if self.vanguard {
            shoe_at::<true>(self.i)
        } else {
            shoe_at::<false>(self.i)
        };
        out.add(jaws.0.unwrap(), self.slot, None, motion_shoe);
        out.add(mesh.0.unwrap(), self.slot, Some(tip), motion);
    }

    fn bomb(&self, out: &mut Outfit, hull: &mut Hull, u: &UnitType) {
        let big = span(u) > 3.;
        let z = self.offset(if big { CRADLE } else { 1.72 }, 0.);
        let p = vec3(
            -0.454 + jet::wing(Some(u)).at(z),
            if big { 0.603 } else { 0.67 },
            z,
        );
        let r = if big { 0.236 } else { 0.173 };
        hull.panel(
            (p + Vec3::Y * (r + 0.112)).into(),
            [0.783, 0.228, 0.122],
            GUNMETAL,
        );
        if big {
            let paint = if u.id.starts_with("vanguard_") {
                0xe59c2c
            } else {
                BONE
            };
            for side in [-1., 1.] {
                let z = p.z + side * LIP;
                let x = p.x;
                hull.tube(vec3(x, 0.935, z), 1.31, 0.066, GUNMETAL);
                let mut panel = Hull::default();
                skin(
                    &mut panel,
                    &[
                        [-0.705, 0.803, 0.923, 0.024],
                        [-0.46, 0.557, 0.935, 0.032],
                        [0.298, 0.539, 0.935, 0.035],
                        [0.644, 0.811, 0.922, 0.022],
                    ],
                    |v| v + vec3(x, 0., z),
                    STEEL,
                );
                panel.panel(
                    [x - 0.046, 0.615, z + side * 0.027],
                    [0.705, 0.086, 0.047],
                    GUNMETAL,
                );
                for dx in [-0.34, -0.235, 0.176] {
                    panel.plate(
                        vec3(x + dx, 0.637, z + side * 0.051),
                        vec3(0.054, 0.123, 0.026),
                        Quat::from_rotation_z(-0.26),
                        paint,
                    );
                }
                fn door_at<const V: bool>(index: usize, left: bool) -> Motion {
                    match (index, left) {
                        (0, true) => leaf::<0, -1, V>,
                        (0, false) => leaf::<0, 1, V>,
                        (_, true) => leaf::<1, -1, V>,
                        (_, false) => leaf::<1, 1, V>,
                    }
                }
                let motion = if self.vanguard {
                    door_at::<true>(self.i, side < 0.)
                } else {
                    door_at::<false>(self.i, side < 0.)
                };
                out.add(panel.0.unwrap(), self.slot, None, motion);
            }
        }
        let mut bomb = Hull::default();
        loft(
            &mut bomb,
            [-0.67, -0.068, 0.068, 0.068],
            |v| v + p,
            [
                ([-0.35, -r, r, r], GUNMETAL),
                ([0.269, -r, r, r], STEEL),
                ([0.36, -r, r, r], 0xe59c2c),
                ([0.536, -0.131, 0.131, 0.131], GUNMETAL),
                ([0.62, -0.045, 0.045, 0.045], DARK),
            ]
            .into_iter(),
        );
        for i in 0..4 {
            let bank = Quat::from_rotation_x(i as f32 * FRAC_PI_2);
            skin(
                &mut bomb,
                &[[0.036, -0.664, -0.404, 0.022], [r, -0.755, -0.614, 0.016]],
                |v| p + bank * v.yzx(),
                STEEL,
            );
        }
        // Two retaining bands make the differences in body diameter clear.
        if self.vanguard {
            for side in [-1., 1.] {
                skin(
                    &mut bomb,
                    &[
                        [-0.604, -0.095, 0.097, 0.061],
                        [-0.18, -0.118, 0.123, 0.045],
                        [0.39, -0.033, 0.029, 0.02],
                    ],
                    |v| p + v + Vec3::Z * side * (0.194 - 0.044 * v.x),
                    GUNMETAL,
                );
            }
        } else {
            for x in [-0.305, 0.169] {
                bomb.tube(p + Vec3::X * x, 0.053, r + 0.021, GUNMETAL);
            }
        }
        self.store(out, u, bomb, p, p + Vec3::Y * (r + 0.012));
    }

    fn missile(&self, out: &mut Outfit, hull: &mut Hull, u: &UnitType, id: &str) {
        let heli = u.helicopter;
        let at = id == "sdf_hellstrike_missile";
        let z = if heli {
            self.offset(if self.count > 2 { 0.85 } else { 1.129 }, 0.453)
        } else {
            self.offset(if self.count > 2 { 1.397 } else { 1.754 }, 0.445)
        };
        let p = if heli {
            vec3(-0.072, 0.47, z)
        } else {
            vec3(-0.451 + jet::wing(Some(u)).at(z), 0.749, z)
        };
        hull.panel(
            (p + vec3(-0.022, 0.177, 0.)).into(),
            [0.61, 0.227, 0.097],
            GUNMETAL,
        );
        let mut missile = Hull::default();
        let r = if at { 0.108 } else { 0.083 };
        let len = if heli { 0.45 } else { 0.642 };
        let tip = p + Vec3::X * (len + 0.25);
        if self.vanguard {
            // Paired knife fins sit outside the gold seeker. The SDF
            // alternative carries an exposed cylindrical locking ring.
            skin(
                &mut missile,
                &[[-len, -r, r, r], [-0.133, -r, r, r * 1.19], [len, -r, r, r]],
                |v| v + p,
                BONE,
            );
            for side in [-1., 1.] {
                skin(
                    &mut missile,
                    &[
                        [0.043, -len - 0.084, len - 0.198, 0.025],
                        [0.169, -len - 0.149, -len + 0.129, 0.009],
                    ],
                    |v| p + vec3(v.y, side * v.z, side * v.x),
                    GUNMETAL,
                );
            }
        } else {
            missile.tube(p, 2. * len, r, if at { STEEL } else { BONE });
            for dx in [0.117, 0.222] {
                missile.tube(p - Vec3::X * (len - dx), 0.063, r + 0.018, GUNMETAL);
            }
        }
        missile.tube(p - Vec3::X * len, 0.083, r + 0.015, DARK);
        missile.tube(
            p + Vec3::X * (len - 0.117),
            0.093,
            r + 0.01,
            if at { 0xcc4725 } else { 0xf1b53d },
        );
        skin(
            &mut missile,
            &[[len, -r, r, r], [len + 0.25, -0.022, 0.022, 0.022]],
            |v| p + v,
            if at { DARK } else { GUNMETAL },
        );
        for i in 0..4 {
            let bank = Quat::from_rotation_x((i as f32 + 0.5) * FRAC_PI_2);
            skin(
                &mut missile,
                &[
                    [r * 0.68, -len, -len + 0.306, 0.019],
                    [0.202, -len - 0.071, -len + 0.059, 0.01],
                ],
                |v| p + bank * v.yzx(),
                STEEL,
            );
        }
        // The guided variants have forward steering vanes and a sensor
        // window in front of the coloured warhead band.
        if !at {
            missile.tube(tip, 0.042, 0.039, if self.vanguard { GOLD } else { MINT });
            for i in 0..4 {
                let bank = Quat::from_rotation_x((i as f32 + 0.5) * FRAC_PI_2);
                skin(
                    &mut missile,
                    &[
                        [r * 0.72, len - 0.348, len - 0.202, 0.012],
                        [0.147, len - 0.39, len - 0.326, 0.007],
                    ],
                    |v| p + bank * v.yzx(),
                    GUNMETAL,
                );
            }
        }
        self.store(out, u, missile, tip, p + Vec3::Y * (r + 0.014));
    }

    fn pod(&self, out: &mut Outfit, hull: &mut Hull, paint: u32, u: &UnitType) {
        let z = self.offset(1.55, 0.);
        let p = vec3(
            -0.42 + jet::wing(Some(u)).at(z),
            if z == 0. { 0.47 } else { 0.68 },
            z,
        );
        hull.panel(
            (p + Vec3::Y * 0.234).into(),
            [0.584, 0.224, 0.123],
            GUNMETAL,
        );
        let mut pod = Hull::default();
        let tip = p + Vec3::X * 0.56;
        if self.vanguard {
            for side in [-1., 1.] {
                let w = if u.id == "vanguard_talon_strike" {
                    0.271
                } else {
                    0.219
                };
                skin(
                    hull,
                    &[
                        [-0.612, -0.091, 0.082, 0.021],
                        [-0.198, -0.123, 0.144, 0.046],
                        [0.508, -0.041, 0.078, 0.018],
                    ],
                    |v| p + v + Vec3::Z * side * w,
                    paint,
                );
                hull.plate(
                    p + vec3(0.161, 0.025, side * (w + 0.032)),
                    vec3(0.363, 0.053, 0.022),
                    Quat::from_rotation_z(0.106),
                    GOLD,
                );
            }
            hull.panel(
                (p + vec3(-0.141, 0.169, 0.)).into(),
                [0.209, 0.053, 0.486],
                GUNMETAL,
            );
        } else {
            for x in [-0.396, 0.134] {
                pod.tube(p + Vec3::X * x, 0.074, 0.209, STEEL);
            }
        }
        if u.id == "vanguard_talon_strike" {
            pod.armour(p, vec3(1.109, 0.36, 0.49), Quat::IDENTITY, 0.041, GUNMETAL);
            pod.panel((p + Vec3::X * 0.206).into(), [0.144, 0.372, 0.494], paint);
            for side in [-1., 1.] {
                for j in 0..4 {
                    pod.plate(
                        p + vec3(-0.428 + j as f32 * 0.101, 0., side * 0.249),
                        vec3(0.054, 0.247, 0.043),
                        Quat::from_rotation_z(-0.26),
                        STEEL,
                    );
                }
            }
            for y in [-0.071, 0.071] {
                for z in [-0.133, 0., 0.133] {
                    let cell = tip + vec3(0., y, z);
                    pod.tube(cell, 0.065, 0.061, STEEL);
                    pod.tube(cell + Vec3::X * 0.032, 0.027, 0.044, DARK);
                }
            }
        } else {
            pod.tube(p, 1.05, 0.169, GUNMETAL);
            pod.tube(p + Vec3::X * 0.342, 0.195, 0.18, paint);
            pod.tube(p - Vec3::X * 0.49, 0.10, 0.182, STEEL);
            pod.tube(p + Vec3::X * 0.5, 0.099, 0.177, STEEL);
            for n in 0..7 {
                let arm = Quat::from_rotation_x(n as f32 * std::f32::consts::TAU / 6.);
                let q = tip + arm * Vec3::Y * (if n == 6 { 0. } else { 0.104 });
                pod.tube(q, 0.042, 0.044, DARK);
                if n < 6 {
                    pod.plate(
                        p + arm * vec3(-0.111, 0.165, 0.),
                        vec3(0.559, 0.041, 0.064),
                        arm,
                        paint,
                    );
                    pod.tube(q + Vec3::X * 0.031, 0.028, 0.026, 0xcc4725);
                }
            }
        }
        let drum_motion: [Motion; 3] = [drum::<0>, drum::<1>, drum::<2>];
        let motion = if u.id == "vanguard_talon_strike" {
            self.recoil::<false>()
        } else {
            drum_motion[self.i]
        };
        out.add(pod.0.unwrap(), self.slot, Some(tip), motion);
    }

    fn recoil<const BEAM: bool>(&self) -> Motion {
        [
            impulse::<0, BEAM>,
            impulse::<1, BEAM>,
            impulse::<2, BEAM>,
            impulse::<3, BEAM>,
        ][self.i]
    }

    fn gun(
        &self,
        out: &mut Outfit,
        hull: &mut Hull,
        u: &UnitType,
        id: &str,
        paint: u32,
        light: u32,
    ) {
        let rotary = id == "sdf_rotary_cannon_air" || id == "vanguard_rotary_assault_cannon";
        let beam = matches!(Projectile::direct(id), Projectile::Instant);
        let side = self.offset(1., 0.);
        let chin = u.helicopter && side == 0. && self.slot != 2;
        let base = if chin {
            vec3(1.481, 0.217, 0.)
        } else if u.helicopter {
            if side == 0. {
                vec3(0.194, 0.181, 0.)
            } else if id == "vanguard_ion_cannon" {
                vec3(-0.221, 0.731, 1.012 * side)
            } else {
                vec3(-0.146, 0.526, 1.113 * side)
            }
        } else {
            match id {
                "sdf_heavy_auto_cannon_hull" if side == 0. => vec3(1.17, 0.618, 0.181),
                "sdf_auto_cannon_30mm_air" if side == 0. && self.count == 3 => {
                    vec3(1.17, 0.618, -0.181)
                }
                "sdf_heavy_auto_cannon_hull" => vec3(-0.13, 0.799, 1.481 * side),
                "vanguard_heavy_bolter_pintle" => vec3(-0.32, 0.792, self.offset(1.427, 0.693)),
                _ if side == 0. => vec3(1.069, 0.705, 0.),
                _ => vec3(0.905, 0.902, 0.474 * side),
            }
        };
        let radius = if chin {
            0.087
        } else if id == "vanguard_turbo_laser" {
            0.174
        } else {
            0.121
        };
        let length = if chin {
            0.64
        } else if beam {
            1.111
        } else {
            0.855
        };
        let tip = base + Vec3::X * length;
        if base.z.abs() > 0.7 && base.y < 0.82 {
            hull.panel(
                (base + Vec3::Y * 0.147).into(),
                [0.411, 0.182, 0.112],
                STEEL,
            );
        }
        hull.tube(base, 0.487, radius + 0.046, GUNMETAL);
        hull.tube(base - Vec3::X * 0.114, 0.086, radius + 0.053, paint);
        let mut gun = Hull::default();
        let mut motion: Motion = if chin {
            traverse
        } else if beam {
            self.recoil::<true>()
        } else {
            self.recoil::<false>()
        };
        if self.vanguard {
            // Fixed cheeks protect the translating emitter or rotating pod.
            for side in [-1., 1.] {
                let q = base + Vec3::Z * side * (radius + 0.049);
                skin(
                    hull,
                    &[
                        [-0.278, -radius * 0.416, radius * 0.485, 0.026],
                        [-0.068, -radius, radius, 0.058],
                        [0.14, -radius * 0.854, radius * 0.861, 0.054],
                        [0.373, -0.028, 0.057, 0.021],
                    ],
                    |p| q + p,
                    paint,
                );
                hull.plate(
                    q + vec3(0.031, 0.008, side * 0.054),
                    vec3(0.251, 0.039, 0.021),
                    Quat::from_rotation_z(0.156),
                    light,
                );
            }
        } else if !rotary {
            for side in [-1., 1.] {
                let q = base + Vec3::Z * side * (radius + 0.047);
                hull.armour(
                    q,
                    vec3(0.47, radius * 1.59, 0.113),
                    Quat::IDENTITY,
                    0.022,
                    paint,
                );
                for n in -1..=1 {
                    hull.panel(
                        (q + vec3(0.109 * n as f32, 0., side * 0.062)).into(),
                        [0.055, radius * 0.991, 0.023],
                        if beam { light } else { GUNMETAL },
                    );
                }
            }
        }
        if rotary {
            motion = if chin {
                gatling::<0>
            } else if !u.helicopter {
                gatling::<2>
            } else if side < 0. {
                gatling::<-1>
            } else {
                gatling::<1>
            };
            for n in 0..6 {
                let rot = Quat::from_rotation_x(n as f32 * std::f32::consts::TAU / 6.);
                let q = tip + rot * Vec3::Y * radius * 0.69;
                gun.tube(q - Vec3::X * length * 0.5, length, radius * 0.27, STEEL);
                gun.tube(q, 0.021, radius * 0.194, DARK);
            }
            for t in [0.333, 0.838] {
                gun.tube(base + Vec3::X * length * t, 0.084, radius * 1.09, DARK);
            }
        } else {
            let paired = matches!(
                id,
                "sdf_auto_cannon_30mm_air"
                    | "sdf_tank_hunter_laser"
                    | "vanguard_air_laser_cannon"
                    | "vanguard_twin_kinetic_rifle"
                    | "vanguard_hurricane_kinetic_array"
            );
            let nozzles: &[f32] = if paired { &[-0.624, 0.624] } else { &[0.] };
            let tube = if paired { radius * 0.56 } else { radius };
            for z in nozzles {
                let offset = Vec3::Z * radius * *z;
                gun.tube(
                    base + offset + Vec3::X * length * 0.5,
                    length,
                    tube * 0.615,
                    STEEL,
                );
                if self.vanguard {
                    let r = tube * 0.875;
                    skin(
                        &mut gun,
                        &[
                            [length * 0.361, -r, r, r],
                            [length * 0.811, -r, r, r],
                            [length - 0.027, -r * 0.511, r * 0.557, r * 0.632],
                        ],
                        |p| p + base + offset,
                        GUNMETAL,
                    );
                    gun.panel(
                        (base + offset + vec3(length * 0.617, r, 0.)).into(),
                        [length * 0.334, 0.026, r],
                        light,
                    );
                } else if !beam {
                    let brake = tip + offset - Vec3::X * 0.131;
                    gun.tube(brake, 0.145, tube * 1.011, GUNMETAL);
                    for j in [0., 0.051] {
                        gun.tube(brake - Vec3::X * j, 0.024, tube * 1.045, STEEL);
                    }
                }
                if beam && !self.vanguard {
                    for i in 0..3 {
                        let q =
                            base + offset + Vec3::X * (0.24 + (length - 0.412) * 0.333 * i as f32);
                        gun.tube(q, 0.057, tube * 1.023, GUNMETAL);
                        gun.tube(q + Vec3::X * 0.035, 0.024, tube * 0.81, light);
                    }
                }
                gun.tube(
                    tip + offset - Vec3::X * 0.066,
                    0.127,
                    tube * 0.893,
                    GUNMETAL,
                );
                gun.tube(
                    tip + offset,
                    0.019,
                    tube * 0.605,
                    if beam { light } else { DARK },
                );
            }
        }
        out.add(gun.0.unwrap(), self.slot, Some(tip), motion);
    }
}
