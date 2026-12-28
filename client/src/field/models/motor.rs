//! Roof stations use the same slot order as the simulation. Equipment lives
//! in chassis coordinates so the receiver and its bore can share one pivot.
use super::*;

pub(super) use hulls::gun_carrier;

mod chassis;
mod hulls;
mod launchers;
mod logistics;
mod riders;
mod skimmers;
#[cfg(test)]
mod tests;

pub(super) fn refit(u: &UnitType, kind: Kind, paint: u32, vanguard: bool) -> Outfit {
    let light = if vanguard { GOLD } else { MINT };
    let mut body = Hull::default();
    tracks::housings(&mut body, kind);
    match kind {
        Kind::Bike => body.bike_frame(paint, light),
        Kind::Array | Kind::Carrier | Kind::Guard | Kind::Radar | Kind::Support => {
            hulls::vehicle(&mut body, kind, paint, vanguard, u.commander)
        }
        Kind::SupplyTruck => body.truck_chassis(paint, light, u.supply_capacity > 1000),
        _ => (),
    }
    let mut out = Outfit::new(if let Some(body) = body.0 {
        Parts {
            body,
            mount: None,
            barrel: None,
        }
    } else {
        painted_parts(kind, None, paint, light)
    });
    let mut deck = Hull::default();
    if kind == Kind::Scout {
        skimmers::dress(&mut out, &mut deck, u, paint, light);
    }
    chassis::fit(&mut out, &mut deck, u, kind, paint, light);
    match kind {
        Kind::Bike => riders::dress(&mut out, u, paint, light),
        Kind::Array => launchers::array(&mut out, u, paint, light),
        Kind::Radar => launchers::radar(&mut out, u, paint, light),
        Kind::Base | Kind::SupplyTruck => logistics::stores(&mut out, u, paint, light, vanguard),
        _ => {
            if kind == Kind::Support || u.commander || u.capacity > 0 {
                logistics::equipment(&mut out, &mut deck, u, kind, paint, light);
            }
            for (slot, weapon) in u.weapons.iter().enumerate() {
                let station = Station {
                    slot,
                    weapon: &weapon.id,
                    paint,
                    light,
                    vanguard,
                };
                match (kind, slot) {
                    (Kind::Scout, _) if !weapon.turret => outrider(&mut out, paint),
                    (Kind::Scout, _) => station.fit::<SKIMMER>(&mut out, &mut deck),
                    (Kind::Support, _) => station.fit::<CAB>(&mut out, &mut deck),
                    (_, 0) => station.fit::<ROOF>(&mut out, &mut deck),
                    (_, _) if weapon.id.ends_with("_at_launcher") => {
                        station.fit::<POD>(&mut out, &mut deck)
                    }
                    _ => station.fit::<AFT>(&mut out, &mut deck),
                }
            }
        }
    }
    if let Some(deck) = deck.0 {
        out.parts.body.merge(&deck).unwrap();
    }
    out
}

fn pivot(p: Vec3, rotation: Quat) -> Transform {
    Transform::from_translation(p - rotation * p).with_rotation(rotation)
}

const ROOF: usize = 0;
const AFT: usize = 1;
const POD: usize = 2;
const CAB: usize = 3;
const SKIMMER: usize = 4;

// Spacing between the three bearings leaves room for each secondary to
// turn independently, even with the main gun trained over the rear deck.
const AXLES: [Vec3; 5] = [
    vec3(0.11, 2.24, 0.),
    vec3(-1.205, 1.914, -0.63),
    vec3(-1.205, 1.914, 0.63),
    vec3(0.62, 1.975, 0.),
    vec3(0.14, 1.705, 0.),
];

fn traverse<const POSITION: usize>(a: &Action) -> Transform {
    pivot(AXLES[POSITION], Quat::from_rotation_y(-a.yaw))
}

fn aim<const POSITION: usize, const BORE: i8, const STROKE: u8>(a: &Action) -> Transform {
    let pitch = if POSITION == POD { 0.08 } else { 0. };
    let motion = traverse::<POSITION>(a)
        * pivot(
            AXLES[POSITION],
            Quat::from_rotation_z(pitch + a.pitch.clamp(-0.045, 0.72)),
        );
    // A shared bearing does not imply a shared breech. The second gun can
    // fire with the first barrel already forward and locked.
    let live = BORE < 0 || a.index == BORE as usize;
    let recoil = if live {
        STROKE as f32 * 0.001 * a.kick
    } else {
        0.
    };
    motion * Transform::from_xyz(-recoil, 0., 0.)
}

fn round<const N: usize, const BORE: i8>(a: &Action) -> Transform {
    let active = BORE < 0 || a.index == BORE as usize;
    if a.load <= 0. || (active && a.age < 0.47) || (BORE == 0 && a.load <= 0.25) {
        return Transform::from_scale(Vec3::ZERO);
    }
    let reload = if active {
        1. - ((a.age - 0.47) / 0.228).clamp(0., 1.)
    } else {
        0.
    };
    aim::<N, -1, 0>(a) * Transform::from_xyz(-0.129 * reload, 0., 0.)
}

struct Station<'a> {
    slot: usize,
    weapon: &'a str,
    vanguard: bool,
    paint: u32,
    light: u32,
}

impl Station<'_> {
    fn fit<const N: usize>(&self, out: &mut Outfit, deck: &mut Hull) {
        let Self {
            slot,
            weapon,
            paint,
            light,
            vanguard,
        } = *self;
        let p = AXLES[N];
        let compact = matches!(N, POD | AFT | CAB);
        let twin = weapon.contains("twin_") || weapon == "sdf_centurion_pulse";
        let missile = N == POD || weapon == "aa_heat";
        let light_gun = compact || weapon.ends_with("_pintle");
        let wide = twin || missile;
        let base = match N {
            SKIMMER => 0.89,
            ROOF => 1.45,
            _ => 1.48,
        };
        let r = if compact {
            0.168
        } else if light_gun {
            0.219
        } else {
            0.308
        };
        let h = p.y - base - 0.135;
        deck.collar(vec3(p.x, base + h * 0.5, p.z), r * 0.82, h, GUNMETAL);
        deck.collar(p - Vec3::Y * 0.193, r, 0.104, paint);
        deck.collar(p - Vec3::Y * 0.132, r * 0.96, 0.043, DARK);
        let mut rest = Hull::default();
        let half = if wide && !compact { 0.259 } else { 0.142 };
        rest.collar(p - Vec3::Y * 0.087, r * 0.93, 0.095, STEEL);
        for s in [-1., 1.] {
            let cheek = p + Vec3::Z * (half + 0.026) * s;
            rest.armour(cheek, vec3(0.3, 0.287, 0.086), Quat::IDENTITY, 0.018, paint);
            rest.add(
                Cylinder::new(0.083, 0.038).mesh().resolution(10).build(),
                Transform::from_translation(cheek + Vec3::Z * s * 0.052)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                GUNMETAL,
            );
            if !light_gun {
                let box_at = p + vec3(-0.137, 0., (half + 0.159) * s);
                rest.armour(
                    box_at,
                    vec3(0.601, 0.32, 0.204),
                    Quat::IDENTITY,
                    0.048,
                    paint,
                );
                rest.plate(
                    box_at + Vec3::Y * 0.164,
                    vec3(0.106, 0.022, 0.132),
                    Quat::IDENTITY,
                    BONE,
                );
                rest.plate(
                    box_at + Vec3::X * 0.301,
                    vec3(0.034, 0.096, 0.133),
                    Quat::IDENTITY,
                    DARK,
                );
                rest.plate(
                    box_at + Vec3::X * 0.326,
                    vec3(0.018, 0.052, 0.086),
                    Quat::IDENTITY,
                    if s > 0. { light } else { GLASS },
                );
                for i in -1..=1 {
                    rest.plate(
                        box_at + vec3(i as f32 * 0.114 - 0.071, 0., s * 0.106),
                        vec3(0.057, 0.18, 0.021),
                        Quat::from_rotation_z(-0.21),
                        GUNMETAL,
                    );
                }
            }
        }
        if weapon.contains("bolter") || weapon == "vanguard_heavy_auto_cannon" {
            let box_at = p + vec3(-0.054, -0.036, half + if light_gun { 0.158 } else { 0.347 });
            rest.armour(
                box_at,
                vec3(0.333, 0.231, 0.196),
                Quat::IDENTITY,
                0.027,
                0x776742,
            );
            rest.plate(
                box_at + Vec3::Y * 0.119,
                vec3(0.336, 0.041, 0.194),
                Quat::IDENTITY,
                GUNMETAL,
            );
            for dx in [-0.092, 0., 0.092] {
                rest.plate(
                    box_at + vec3(dx, 0., 0.099),
                    vec3(0.028, 0.181, 0.019),
                    Quat::IDENTITY,
                    STEEL,
                );
            }
        }
        // A conical sight on the left cheek and a cut-out face shield
        // distinguish the hand-served pintle from a remote twin station.
        if light_gun && !missile {
            let shield = p + vec3(0.111, 0.016, -0.204);
            rest.armour(
                shield,
                vec3(0.118, 0.392, 0.308),
                Quat::from_rotation_z(0.18),
                0.036,
                paint,
            );
            rest.panel(
                [p.x + 0.163, p.y + 0.077, p.z - 0.212],
                [0.053, 0.072, 0.19],
                GLASS,
            );
            rest.panel(
                [p.x + 0.165, p.y - 0.074, p.z - 0.212],
                [0.056, 0.072, 0.128],
                BONE,
            );
        }
        if missile && N == POD {
            let rear = p + vec3(-0.274, 0., 0.224);
            rest.tube(rear, 0.544, 0.083, STEEL);
            rest.tube(rear + Vec3::X * 0.279, 0.061, 0.074, GLASS);
            rest.panel([p.x - 0.181, p.y + 0.157, p.z], [0.287, 0.078, 0.268], DARK);
            rest.panel(
                [p.x - 0.181, p.y + 0.193, p.z],
                [0.274, 0.043, 0.203],
                paint,
            );
        }
        if !light_gun {
            let at = p + vec3(-0.211, 0.198, -half - 0.154);
            rest.armour(
                at,
                vec3(0.276, 0.124, 0.173),
                Quat::IDENTITY,
                0.027,
                GUNMETAL,
            );
            rest.plate(
                at + Vec3::X * 0.139,
                vec3(0.029, 0.071, 0.132),
                Quat::IDENTITY,
                light,
            );
        }
        if !missile && !compact {
            if vanguard {
                // Swept lower guards taper into the receiver behind the breech.
                for side in [-1., 1.] {
                    let z = half + if light_gun { 0.276 } else { 0.285 };
                    rest.prism(
                        [
                            [p.x - 0.428, p.z + side * z],
                            [p.x - 0.282, p.z + side * 0.094],
                            [p.x + 0.209, p.z + side * 0.112],
                            [p.x + 0.18, p.z + side * z * 0.627],
                        ],
                        p.y - 0.158,
                        p.y - 0.095,
                        paint,
                    );
                    let at = p + vec3(-0.26, 0., side * (half + 0.081));
                    rest.armour(
                        at,
                        vec3(0.493, 0.183, 0.168),
                        Quat::from_rotation_z(-0.364),
                        0.027,
                        paint,
                    );
                    rest.plate(
                        at + vec3(-0.093, 0.057, side * 0.086),
                        vec3(0.181, 0.048, 0.019),
                        Quat::from_rotation_z(-0.364),
                        GOLD,
                    );
                }
            } else {
                // A protected central sight spans the breech above the bore.
                rest.armour(
                    p + vec3(-0.163, 0.159, 0.),
                    vec3(0.336, 0.144, half * 2.25),
                    Quat::IDENTITY,
                    0.026,
                    GUNMETAL,
                );
                rest.panel(
                    [p.x + 0.011, p.y + 0.172, p.z],
                    [0.034, 0.073, half * 1.63],
                    MINT,
                );
                rest.panel(
                    [p.x - 0.161, p.y + 0.231, p.z],
                    [0.241, 0.023, half * 1.91],
                    paint,
                );
            }
        }
        out.add(rest.0.unwrap(), slot, None, traverse::<N>);
        let paired = twin || weapon == "aa_heat";
        let length = match weapon {
            "sdf_rapid_laser_cannon" => 1.174,
            "vanguard_twin_heavy_auto_cannon" => 1.29,
            "vanguard_heavy_fusion_cannon" => 0.902,
            _ if compact => 0.556,
            _ if light_gun => 0.758,
            _ => 1.02,
        };
        for &z in if paired {
            &[-0.115, 0.115][..]
        } else {
            &[0.][..]
        } {
            let axis = p + Vec3::Z * z;
            let mut barrel = Hull::default();
            let mut slide = Hull::default();
            let tip = axis + Vec3::X * length;
            if missile {
                barrel.armour(
                    axis + Vec3::X * 0.036,
                    vec3(length * 1.55, 0.199, 0.201),
                    Quat::IDENTITY,
                    0.023,
                    paint,
                );
                for x in [-0.31, 0.62] {
                    barrel.plate(
                        axis + Vec3::X * x * length,
                        vec3(0.064, 0.211, 0.213),
                        Quat::IDENTITY,
                        STEEL,
                    );
                }
                barrel.tube(tip - Vec3::X * 0.138, 0.17, 0.084, DARK);
                barrel.muzzle(tip, 0.095, GUNMETAL, EMBER);
                barrel.tube(axis - Vec3::X * length * 0.75, 0.112, 0.089, STEEL);
                // Sight line on the casing and a visible missile behind
                // the rim, withdrawn quickly when that tube is expended.
                barrel.plate(
                    axis + vec3(length * 0.145, 0.099, 0.),
                    vec3(length * 0.625, 0.024, 0.097),
                    Quat::IDENTITY,
                    DARK,
                );
                barrel.plate(
                    axis + vec3(length * 0.376, 0.112, 0.),
                    vec3(length * 0.134, 0.021, 0.072),
                    Quat::IDENTITY,
                    BONE,
                );
                slide.tube(tip, 0.083, 0.052, light);
                slide.tube(tip + Vec3::X * 0.05, 0.042, 0.034, BONE);
            } else {
                if vanguard && weapon.contains("bolter") {
                    barrel.armour(
                        axis + Vec3::X * (length * 0.49),
                        vec3(length * 0.562, 0.159, 0.182),
                        Quat::IDENTITY,
                        0.02,
                        GUNMETAL,
                    );
                    barrel.plate(
                        axis + Vec3::X * (length * 0.484) + Vec3::Y * 0.083,
                        vec3(length * 0.469, 0.036, 0.116),
                        Quat::IDENTITY,
                        paint,
                    );
                }
                let energy = weapon.contains("laser")
                    || weapon.contains("pulse")
                    || weapon.contains("fusion");
                barrel.armour(
                    axis - Vec3::X * 0.035,
                    vec3(0.459, 0.177, 0.172),
                    Quat::IDENTITY,
                    0.027,
                    GUNMETAL,
                );
                barrel.plate(
                    axis + vec3(-0.052, 0.094, 0.),
                    vec3(0.225, 0.037, 0.104),
                    Quat::IDENTITY,
                    STEEL,
                );
                let radius = if weapon.contains("fusion") {
                    0.111
                } else if light_gun {
                    0.049
                } else {
                    0.067
                };
                barrel.tube(
                    axis + Vec3::X * (length * 0.5),
                    length - radius,
                    radius * 0.82,
                    STEEL,
                );
                if energy {
                    let rings = if weapon.contains("fusion") { 5 } else { 3 };
                    // A moving focusing sleeve travels along the emitter.
                    slide.tube(tip - Vec3::X * 0.168, 0.082, radius * 1.421, GUNMETAL);
                    slide.tube(tip - Vec3::X * 0.121, 0.029, radius * 1.392, light);
                    if weapon == "sdf_rapid_laser_cannon" {
                        for sign in [-1., 1.] {
                            let p = axis + Vec3::Z * sign * 0.103;
                            barrel.tube(p + Vec3::X * 0.539, 0.684, 0.045, STEEL);
                            barrel.tube(p + Vec3::X * 0.855, 0.131, 0.058, GUNMETAL);
                            barrel.tube(p + Vec3::X * 0.929, 0.038, 0.049, light);
                        }
                        barrel.armour(
                            axis + Vec3::X * 0.695,
                            vec3(0.105, 0.167, 0.334),
                            Quat::IDENTITY,
                            0.034,
                            paint,
                        );
                    }
                    for n in 0..rings {
                        let x = 0.216 + (length - 0.445) * n as f32 / rings as f32;
                        barrel.tube(
                            axis + Vec3::X * x,
                            0.044,
                            radius * 1.52,
                            if n % 2 == 0 { paint } else { light },
                        );
                    }
                } else {
                    // Top charging handle moves farther than the receiver.
                    slide.plate(
                        axis + vec3(-0.044, 0.129, 0.),
                        vec3(0.114, 0.049, 0.123),
                        Quat::IDENTITY,
                        paint,
                    );
                    slide.plate(
                        axis + vec3(-0.021, 0.158, 0.),
                        vec3(0.067, 0.025, 0.099),
                        Quat::IDENTITY,
                        STEEL,
                    );
                    barrel.tube(axis + Vec3::X * 0.284, 0.179, radius * 1.27, DARK);
                    barrel.tube(axis + Vec3::X * 0.337, 0.047, radius * 1.39, paint);
                    barrel.tube(tip - Vec3::X * 0.128, 0.049, radius * 1.15, BONE);
                }
                barrel.muzzle(
                    tip,
                    radius * 1.16,
                    GUNMETAL,
                    if energy { light } else { 0x0d1119 },
                );
            }
            let motion: fn(&Action) -> Transform = match weapon {
                "aa_heat" => aim::<N, -1, 0>,
                _ if missile => aim::<N, -1, 0>,
                "sdf_centurion_pulse" if z < 0. => aim::<N, 0, 49>,
                "sdf_centurion_pulse" => aim::<N, 1, 49>,
                _ if paired && z < 0. => aim::<N, 0, 119>,
                _ if paired => aim::<N, 1, 119>,
                "vanguard_heavy_fusion_cannon" => aim::<N, -1, 143>,
                "vanguard_heavy_auto_cannon" => aim::<N, -1, 91>,
                _ if weapon.contains("laser") || weapon.contains("pulse") => aim::<N, -1, 33>,
                _ => aim::<N, -1, 71>,
            };
            out.add(barrel.0.unwrap(), slot, Some(tip), motion);
            out.add(
                slide.0.unwrap(),
                slot,
                None,
                match (missile, paired, z < 0.) {
                    (true, false, _) => round::<N, -1>,
                    (true, true, true) => round::<N, 0>,
                    (true, true, false) => round::<N, 1>,
                    (false, false, _) => aim::<N, -1, 163>,
                    (false, true, true) => aim::<N, 0, 172>,
                    (false, true, false) => aim::<N, 1, 172>,
                },
            );
        }
    }
}

fn carbine(p: Vec3, length: f32, paint: u32) -> (Mesh, Vec3) {
    let mut rail = Hull::default();
    let tip = p + Vec3::X * length;
    rail.armour(p, vec3(0.484, 0.139, 0.132), Quat::IDENTITY, 0.022, paint);
    rail.plate(
        p + Vec3::Y * 0.073,
        vec3(0.355, 0.043, 0.059),
        Quat::IDENTITY,
        DARK,
    );
    rail.tube(p + Vec3::X * length * 0.5, length - 0.035, 0.035, STEEL);
    rail.tube(p + Vec3::X * 0.267, 0.194, 0.059, GUNMETAL);
    rail.tube(tip - Vec3::X * 0.091, 0.047, 0.051, BONE);
    rail.plate(
        p + vec3(0.031, -0.074, -0.034),
        vec3(0.137, 0.097, 0.131),
        Quat::from_rotation_z(-0.211),
        GUNMETAL,
    );
    rail.muzzle(tip, 0.048, GUNMETAL, 0x101116);
    (rail.0.unwrap(), tip)
}

fn outrider(out: &mut Outfit, paint: u32) {
    for side in [-1., 1.] {
        let (gun, tip) = carbine(vec3(1.232, 0.848, side * 0.531), 0.693, paint);
        fn slide<const SIDE: usize>(a: &Action) -> Transform {
            Transform::from_xyz(if a.index == SIDE { -0.087 * a.kick } else { 0. }, 0., 0.)
        }
        out.add(
            gun,
            0,
            Some(tip),
            if side < 0. { slide::<0> } else { slide::<1> },
        );
    }
}

/// Lateral and longitudinal suspension travel relative to a wheeled APC.
/// Wide tracked vehicles resist roll. Low fan hulls lean into turns.
pub(in crate::field) fn ride(u: &UnitType) -> (f32, f32) {
    match u.id.as_str() {
        "vanguard_outrider" => (4.86, 1.34),
        "vanguard_swift_skimmer_auto" => (4.19, 1.22),
        "vanguard_swift_skimmer_fusion" => (3.32, 0.98),
        "vanguard_swift_skimmer_missile" => (3.65, 1.12),
        "vanguard_scout_skimmer" => (4.02, 1.15),
        "vanguard_command_skimmer" => (3.12, 0.91),
        "vanguard_recon_bike" => (1.17, 1.5),
        "vanguard_spur" => (0.95, 1.19),
        "support_truck_small" => (1.28, 1.31),
        "support_truck" => (1.42, 1.07),
        "support_truck_heavy" => (1.57, 0.83),
        "sdf_scout_carrier" => (1.22, 1.19),
        "sdf_transport_truck" | "vanguard_supply_transport" => (1.32, 1.12),
        "sdf_command_rover" => (1.42, 0.91),
        "sdf_horizon" => (1.51, 0.73),
        "vanguard_zenith" => (1.89, 0.97),
        "sdf_sunflare" => (1.23, 0.89),
        "sdf_cloudguard" => (1.41, 0.74),
        "vanguard_skyguard" => (1.68, 0.89),
        "vanguard_tempest" => (0.69, 0.78),
        "sdf_skysweeper" => (0.48, 0.54),
        _ if u.capacity > 0 && u.id.starts_with("vanguard_") => match classify(u) {
            Kind::Carrier => (0.73, 0.92 - 0.073 * u.weapons.len() as f32),
            Kind::Guard => (1.31, 1.32 - 0.086 * u.weapons.len() as f32),
            _ => (1., 1.),
        },
        _ if u.capacity > 0 => match classify(u) {
            Kind::Carrier => (0.55, 0.84 - 0.082 * u.weapons.len() as f32),
            Kind::Guard | Kind::Support => (0.94, 1.07 - 0.079 * u.weapons.len() as f32),
            _ => (1., 1.),
        },
        _ => (1., 1.),
    }
}
