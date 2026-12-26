//! Shared vertex-coloured chassis, articulated parts and stride poses.
//! No individual unit needs to allocate or rebuild geometry while moving.
use bevy::prelude::*;
use isle_rules::catalog::{AirDefence, UnitType};
use std::f32::consts::FRAC_PI_2;

mod assault;
mod relay;
pub(super) use relay::relay;
mod tanks;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Scout,
    Guard,
    Titan,
    BastionCommand,
    BastionHunter,
    BastionRotary,
    BastionSiege,
    Behemoth,
    Hunter,
    HunterCommand,
    HunterLaser,
    MissileTank,
    Squad,
    Lift,
    Jet,
    Support,
    Array,
    Battery,
    Walker,
    Carrier,
    Towed,
    TrackedAA,
    Radar,
    Base,
    FieldGun,
    SupplyTruck,
    Bike,
    JumpSquad,
}
pub(super) const KINDS: [Kind; 28] = [
    Kind::Scout,
    Kind::Guard,
    Kind::Titan,
    Kind::BastionCommand,
    Kind::BastionHunter,
    Kind::BastionRotary,
    Kind::BastionSiege,
    Kind::Behemoth,
    Kind::Hunter,
    Kind::HunterCommand,
    Kind::HunterLaser,
    Kind::MissileTank,
    Kind::Squad,
    Kind::Lift,
    Kind::Jet,
    Kind::Support,
    Kind::Array,
    Kind::Battery,
    Kind::Walker,
    Kind::Carrier,
    Kind::Towed,
    Kind::TrackedAA,
    Kind::Radar,
    Kind::Base,
    Kind::FieldGun,
    Kind::SupplyTruck,
    Kind::Bike,
    Kind::JumpSquad,
];

impl Kind {
    pub(super) fn squad(self) -> bool {
        matches!(self, Self::Squad | Self::JumpSquad)
    }
    /// Metres per local mesh unit. Hulls share modelling conventions, but a
    /// squad's helmet height and a crawler's wheelbase are different rulers.
    pub(super) fn metres(self) -> f32 {
        match self {
            Self::Squad | Self::JumpSquad => 1.2,
            Self::Bike => 1.,
            Self::Scout | Self::SupplyTruck => 2.1,
            Self::Guard
            | Self::Carrier
            | Self::TrackedAA
            | Self::Towed
            | Self::FieldGun
            | Self::Radar => 2.4,
            Self::Walker | Self::Support | Self::Array => 2.6,
            Self::Base => 2.4,
            Self::Behemoth => 11.5,
            Self::Battery
            | Self::Titan
            | Self::BastionCommand
            | Self::BastionHunter
            | Self::BastionRotary
            | Self::BastionSiege
            | Self::Hunter
            | Self::HunterCommand
            | Self::HunterLaser
            | Self::MissileTank => 3.,
            Self::Lift => 3.8,
            Self::Jet => 4.2,
        }
    }

    /// Use a tactical symbol when a typical hull spans less than eight pixels.
    pub(super) fn uses_icon(self, metres_per_pixel: f32) -> bool {
        self.metres() * 3.7 < 8. * metres_per_pixel
    }

    pub(super) fn altitude(self) -> f32 {
        match self {
            Self::Lift => 42.,
            Self::Jet => 64.,
            _ => 0.,
        }
    }
}

pub(super) fn classify(data: &UnitType) -> Kind {
    match data.category.as_str() {
        _ if data.helicopter => Kind::Lift,
        "AIR" => Kind::Jet,
        "LOG" if data.id == "support_fob" => Kind::Base,
        "LOG" if data.supply_capacity > 0 => Kind::SupplyTruck,
        "LOG" => Kind::Support,
        "AA" => match data.air_defence {
            Some(AirDefence::Manpads) => Kind::Squad,
            Some(AirDefence::Gun) if data.can_be_transported => Kind::Towed,
            Some(AirDefence::Gun) => Kind::TrackedAA,
            _ if data.plane_sight > 0. => Kind::Radar,
            _ => Kind::Array,
        },
        "ART" if data.towed() => Kind::FieldGun,
        "ART" => Kind::Battery,
        _ if data.id.contains("_walker") || data.id.starts_with("vanguard_exo_armor") => {
            Kind::Walker
        }
        _ if data.id.starts_with("sdf_centurion") || data.id.starts_with("vanguard_heavy_ifv") => {
            Kind::Carrier
        }
        _ if data.capacity > 0 => Kind::Guard,
        "REC" if data.can_be_transported => Kind::Squad,
        "REC" => Kind::Scout,
        "TNK" => match data.id.as_str() {
            "sdf_bastion_commander" => Kind::BastionCommand,
            "sdf_bastion_mbt_hunter" => Kind::BastionHunter,
            "sdf_bastion_mbt_rotary" => Kind::BastionRotary,
            "sdf_bastion_mbt_siege" => Kind::BastionSiege,
            "sdf_behemoth" => Kind::Behemoth,
            "vanguard_hunter_tank" => Kind::Hunter,
            "vanguard_hunter_command" => Kind::HunterCommand,
            "vanguard_hunter_tank_laser" => Kind::HunterLaser,
            "vanguard_missile_tank" => Kind::MissileTank,
            _ => Kind::Titan,
        },
        "INF" if data.jump_pack() => Kind::JumpSquad,
        "INF" if data.assault_bike() => Kind::Bike,
        "INF" if data.can_be_transported => Kind::Squad,
        _ => Kind::Scout,
    }
}

// The catalogue's model_count sets damage thresholds, not a count of
// independently controlled hulls. Only squads deploy multiple figures.
pub(crate) fn deployed(unit: &UnitType) -> String {
    match classify(unit) {
        Kind::Squad | Kind::JumpSquad => {
            let n = unit.model_count.max(1);
            format!("{n} troop{}", if n == 1 { "" } else { "s" })
        }
        Kind::Jet | Kind::Lift => "1 aircraft".into(),
        Kind::Walker => "1 walker".into(),
        Kind::Towed | Kind::FieldGun => "1 gun".into(),
        Kind::Battery if unit.can_be_transported => "1 mortar".into(),
        Kind::Base => "1 base".into(),
        _ => "1 vehicle".into(),
    }
}

const DARK: u32 = 0x1c222d;
const GUNMETAL: u32 = 0x364454;
const AZURE: u32 = 0x65eaff;
const EMBER: u32 = 0xff9937;
const STEEL: u32 = 0x647587;
const GLASS: u32 = 0x10334c;
const BONE: u32 = 0xfff6ca;

#[derive(Default)]
struct Hull(Option<Mesh>);

// The foot travels backwards relative to the body while planted. The other
// foot clears the ground and comes back under the corresponding hip.
fn step(phase: Option<f32>, side: f32) -> (f32, f32) {
    let Some(t) = phase else {
        return (side * 0.48, 0.);
    };
    let (sin, cos) = t.sin_cos();
    (side * cos, (-side * sin).max(0.))
}

impl Hull {
    fn limb(&mut self, a: Vec3, b: Vec3, width: f32, depth: f32, rgb: u32) {
        self.plate(
            (a + b) * 0.5,
            vec3(width, a.distance(b) + 0.04, depth),
            Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()),
            rgb,
        );
    }

    fn add(&mut self, mut mesh: Mesh, pose: Transform, rgb: u32) {
        let color = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_linear();
        let power = if matches!(rgb, AZURE | EMBER) {
            7.
        } else if rgb == BONE {
            2.1
        } else {
            1.
        };
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_COLOR,
            vec![
                [
                    color.red * power,
                    color.green * power,
                    color.blue * power,
                    1.
                ];
                mesh.count_vertices()
            ],
        );
        mesh.transform_by(pose);
        if let Some(body) = &mut self.0 {
            body.merge(&mesh).expect("compatible primitive meshes");
        } else {
            self.0 = Some(mesh);
        }
    }

    fn panel(&mut self, pos: [f32; 3], size: [f32; 3], rgb: u32) {
        self.add(
            Cuboid::default().into(),
            Transform::from_translation(pos.into()).with_scale(size.into()),
            rgb,
        );
    }

    fn plate(&mut self, p: Vec3, size: Vec3, rotation: Quat, color: u32) {
        self.add(
            Cuboid::default().into(),
            Transform::from_translation(p)
                .with_rotation(rotation)
                .with_scale(size),
            color,
        );
    }

    fn collar(&mut self, p: Vec3, radius: f32, height: f32, color: u32) {
        self.add(
            Cylinder::new(radius, height).mesh().resolution(8).build(),
            Transform::from_translation(p),
            color,
        );
    }

    // The armoury groups bodies in one mesh. On the battlefield each
    // member uses the same geometry at its own position and stride.
    fn soldiers(
        &mut self,
        paint: u32,
        light: u32,
        stride: Option<f32>,
        crouch: f32,
        jump: bool,
        positions: impl IntoIterator<Item = (f32, f32, bool)>,
    ) {
        for (x, z, leader) in positions {
            // Plant both feet, bend the knees and bring the head down over
            // the forward foot. Preserve limb thickness and helmet size.
            let bend = crouch.clamp(0., 1.);
            let bob = stride.map_or(0., |t| t.sin().abs() * 0.045) - 0.36 * bend;
            let origin = vec3(x, bob, z);
            if jump {
                self.pack(origin, paint, light);
            }
            for side in [-1., 1.] {
                let (forward, lift) = step(stride, -side);
                let foot = vec3(x + forward * 0.28, lift * 0.14, z + side * 0.18);
                self.panel(
                    (foot + vec3(0.06, 0.1, 0.)).into(),
                    [0.39, 0.20, 0.22],
                    DARK,
                );
                let hip = origin + vec3(0., 0.72, side * 0.18);
                let ankle = foot + Vec3::Y * 0.14;
                let knee = (hip + ankle) * 0.5 + Vec3::X * (0.05 + 0.125 * lift + 0.205 * bend);
                self.limb(hip, knee, 0.24, 0.22, GUNMETAL);
                self.limb(knee, ankle, 0.2, 0.21, DARK);
                self.panel((knee + Vec3::X * 0.11).into(), [0.1, 0.17, 0.21], STEEL);
                let arm = origin + vec3(-forward * 0.115, 1., 0.37 * side);
                self.plate(
                    arm,
                    vec3(0.44, 0.34, 0.26),
                    Quat::from_rotation_x(-side * 0.29),
                    paint,
                );
                self.panel(
                    (arm + vec3(0.07, 0.18, 0.)).into(),
                    [0.09, 0.055, 0.24],
                    if leader { BONE } else { STEEL },
                );
                self.plate(
                    arm + vec3(0.17, -0.25, 0.),
                    vec3(0.54, 0.21, 0.20),
                    Quat::from_rotation_z(0.15),
                    GUNMETAL,
                );
            }
            self.collar(origin + Vec3::Y * 0.67, 0.27, 0.17, DARK);
            self.panel([x, bob + 0.94, z], [0.48, 0.51, 0.59], paint);
            self.panel([x - 0.29, bob + 0.95, z], [0.22, 0.55, 0.58], DARK);
            self.panel([x - 0.3, bob + 1.24, z], [0.18, 0.075, 0.38], STEEL);
            let helm = origin + vec3(0.09 + 0.1 * bend, 1.38 - 0.08 * bend, 0.);
            self.collar(helm, 0.26, 0.40, if leader { BONE } else { paint });
            self.panel(
                (helm + vec3(0.19, -0.02, 0.)).into(),
                [0.16, 0.22, 0.41],
                DARK,
            );
            self.panel(
                (helm + vec3(0.27, 0.01, 0.)).into(),
                [0.024, 0.086, 0.35],
                light,
            );
            self.panel(
                (helm + vec3(-0.04, 0.21, 0.)).into(),
                [0.32, 0.044, 0.09],
                GUNMETAL,
            );
        }
    }

    fn walker(&mut self, paint: u32, light: u32, stride: Option<f32>) {
        for side in [-1., 1.] {
            let (forward, lift) = step(stride, side);
            let foot = vec3(forward * 0.73, lift * 0.35, side * 0.84);
            self.panel((foot + Vec3::Y * 0.17).into(), [1.25, 0.34, 0.75], DARK);
            self.panel(
                (foot + vec3(0.13, 0.34, 0.)).into(),
                [0.91, 0.23, 0.77],
                STEEL,
            );
            let ankle = foot + Vec3::Y * 0.34;
            let hip = vec3(0., 1.78, side * 0.79);
            let knee = (hip + ankle) * 0.5 + Vec3::X * (0.38 + lift * 0.25);
            self.limb(ankle, knee, 0.49, 0.56, GUNMETAL);
            self.limb(knee, hip, 0.52, 0.47, DARK);
            self.panel(knee.into(), [0.65, 0.43, 0.77], paint);
            self.plate(
                vec3(0., 2.29, side * 1.07),
                vec3(1.54, 0.87, 0.84),
                Quat::from_rotation_x(-side * 0.26),
                paint,
            );
            self.panel([0.31, 2.75, side * 0.99], [0.25, 0.08, 0.73], BONE);
            self.panel([0.15, 1.75, side * 1.15], [1.46, 0.42, 0.62], GUNMETAL);
            self.panel([0.88, 1.75, side * 1.15], [0.071, 0.13, 0.31], light);
        }
        self.collar(vec3(0., 1.78, 0.), 0.95, 0.57, DARK);
        self.panel([0., 2.26, 0.], [1.86, 1.34, 1.29], STEEL);
        self.collar(vec3(0.39, 2.68, 0.), 0.66, 0.81, paint);
        self.panel([0.96, 2.67, 0.], [0.34, 0.47, 0.9], DARK);
        self.panel([1.16, 2.72, 0.], [0.08, 0.16, 0.64], light);
        for x in [-0.78, -0.57, -0.36] {
            self.panel([x, 2.95, 0.], [0.09, 0.061, 1.09], DARK);
        }
    }

    // Low, split-wing skimmer with a long glazed canopy and swept fins.
    fn scout(&mut self, paint: u32, light: u32) {
        self.panel([-0.1, 0.59, 0.], [2.55, 0.38, 0.98], DARK);
        self.panel([0.24, 0.85, 0.], [2.78, 0.39, 0.94], paint);
        self.panel([0.11, 1.14, 0.], [1.31, 0.26, 0.72], GLASS);
        self.panel([0.58, 1.28, 0.], [0.13, 0.03, 0.72], light);
        self.panel([1.64, 0.9, 0.], [0.06, 0.14, 0.52], BONE);
        for side in [-1., 1.] {
            let yaw = Quat::from_rotation_y(side * 0.4);
            for (x, y, z, length, height, paint) in [
                (-0.22, 0.71, 0.7, 2.37, 0.36, paint),
                (-0.92, 0.97, 1., 0.69, 0.18, DARK),
                (-0.69, 1.08, 0.91, 0.16, 0.06, BONE),
                (-1.39, 0.72, 1.19, 0.21, 0.21, light),
            ] {
                self.add(
                    Cuboid::new(length, height, 0.44).into(),
                    Transform::from_xyz(x, y, z * side).with_rotation(yaw),
                    paint,
                );
            }
        }
    }

    // Sloped glacis, two continuous track belts, troop hatches and a bright
    // roof stripe distinguish a tracked carrier from the four-pod crawler.
    fn carrier(&mut self, paint: u32, light: u32) {
        self.panel([0., 0.52, 0.], [3.58, 0.72, 1.98], DARK);
        self.panel([-0.21, 1.04, 0.], [2.93, 0.84, 1.84], paint);
        self.plate(
            vec3(1.45, 1., 0.),
            vec3(1.03, 0.44, 1.76),
            Quat::from_rotation_z(-0.64),
            GUNMETAL,
        );
        self.plate(
            vec3(1.51, 1.23, 0.),
            vec3(0.31, 0.14, 1.41),
            Quat::from_rotation_z(-0.64),
            GLASS,
        );
        self.panel([0.06, 1.49, 0.], [0.36, 0.08, 1.82], BONE);
        for side in [-1., 1.] {
            let track = side * 1.1;
            self.panel([0., 0.49, track], [3.72, 0.91, 0.56], DARK);
            self.panel([0., 0.96, track], [3.66, 0.19, 0.62], STEEL);
            self.panel([1.87, 0.82, track], [0.1, 0.16, 0.36], light);
            for n in 0..6 {
                let x = n as f32 * 0.6 - 1.5;
                self.panel([x, 0.54, side * 1.4], [0.27, 0.5, 0.09], GUNMETAL);
                self.panel(
                    [x, 1.08, track],
                    [0.53, 0.16, 0.54],
                    if n == 4 { BONE } else { paint },
                );
            }
            self.collar(vec3(-0.62, 1.53, side * 0.47), 0.36, 0.18, GUNMETAL);
            self.collar(vec3(-0.62, 1.65, side * 0.47), 0.23, 0.08, STEEL);
            for n in 0..3 {
                self.panel(
                    [-1.53 + 0.151 * n as f32, 1.51, side * 0.41],
                    [0.093, 0.12, 0.56],
                    DARK,
                );
            }
        }
        self.panel([0.75, 1.54, 0.], [0.81, 0.34, 1.32], GUNMETAL);
        self.panel([1.16, 1.57, 0.], [0.08, 0.12, 0.92], light);
        self.panel([0.75, 1.76, 0.], [0.71, 0.11, 1.19], paint);
    }

    // The original six-wheeled Black Isle rover, with a roof stripe.
    fn guard(&mut self, paint: u32) {
        self.panel([0., 0.52, 0.], [3.35, 0.39, 1.44], DARK);
        self.panel([0., 0.8, 0.], [3.22, 0.45, 1.75], paint);
        self.panel([0.30, 1.16, 0.], [1.95, 0.51, 1.49], GLASS);
        self.panel([0.18, 1.47, 0.], [1.82, 0.15, 1.6], paint);
        self.panel([0.18, 1.56, 0.], [0.39, 0.04, 1.56], BONE);
        for side in [-1., 1.] {
            self.panel([1.625, 0.84, 0.57 * side], [0.06, 0.16, 0.38], BONE);
            self.panel([-1.62, 0.84, 0.57 * side], [0.06, 0.18, 0.26], 0xff5539);
            self.panel([-1.14, 1.14, 0.39 * side], [0.67, 0.27, 0.62], STEEL);
            self.panel([0.66, 1.18, 0.75 * side], [0.14, 0.56, 0.06], paint);
            for x in [-1.09, -0.1, 1.02] {
                for (z, scale, color) in
                    [(0.88, 1., DARK), (1.02, 0.61, STEEL), (1.09, 0.32, paint)]
                {
                    self.add(
                        Cylinder::new(0.415, 0.38).mesh().resolution(12).build(),
                        Transform::from_xyz(x, 0.46, side * z)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::splat(scale)),
                        color,
                    );
                }
            }
        }
    }

    // Cab-over six-wheeler. Keep the load visible above the low drop sides.
    fn supply_truck(&mut self, paint: u32, light: u32) {
        const TIMBER: u32 = 0xb48954;
        const LID: u32 = 0xd8af74;
        self.panel([0., 0.63, 0.], [4.78, 0.38, 1.42], DARK);
        self.panel([-0.79, 0.99, 0.], [3.31, 0.2, 2.04], GUNMETAL);
        self.panel([1.64, 1.16, 0.], [1.49, 0.62, 1.94], paint);
        self.panel([1.58, 1.73, 0.], [1.36, 0.56, 1.85], GLASS);
        self.panel([1.55, 2.06, 0.], [1.52, 0.16, 2.], paint);
        self.panel([2.27, 1.74, 0.], [0.06, 0.56, 0.08], GUNMETAL);
        self.panel([2.41, 0.78, 0.], [0.19, 0.23, 2.05], STEEL);
        for y in [1.01, 1.17, 1.33] {
            self.panel([2.39, y, 0.], [0.06, 0.09, 1.12], DARK);
        }
        for side in [-1., 1.] {
            self.panel([2.39, 1.12, side * 0.77], [0.09, 0.19, 0.29], light);
            self.panel([1.07, 1.7, side * 0.92], [0.32, 0.67, 0.08], paint);
            self.panel([1.7, 0.92, side * 0.92], [1.22, 0.13, 0.4], GUNMETAL);
            for x in [-1.91, -0.9, 1.7] {
                for (radius, z, color) in [
                    (0.46, 0.89, DARK),
                    (0.23, 0.94, STEEL),
                    (0.12, 0.97, GUNMETAL),
                ] {
                    self.add(
                        Cylinder::new(radius, 0.43).mesh().resolution(12).build(),
                        Transform::from_xyz(x, 0.46, side * z)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        color,
                    );
                }
            }
            self.panel([-0.79, 1.27, side * 0.97], [3.31, 0.38, 0.1], paint);
            self.panel([-2.46, 1.11, side * 0.79], [0.06, 0.14, 0.25], 0xff5539);
        }
        for x in [-2.39, 0.8] {
            self.panel([x, 1.29, 0.], [0.1, 0.41, 1.87], paint);
        }
        // Three pallet rows with two cases each, cinched to the bed.
        for (x, height) in [(-1.82, 0.72), (-0.79, 0.57), (0.24, 0.85)] {
            for z in [-0.45, 0.45] {
                self.panel([x, 1.09 + height * 0.5, z], [0.93, height, 0.82], TIMBER);
                self.panel([x, 1.13 + height, z], [0.96, 0.1, 0.85], LID);
            }
            self.panel([x, 1.2 + height, 0.], [0.14, 0.06, 2.08], DARK);
            for side in [-1., 1.] {
                self.panel(
                    [x, 1.08 + height * 0.5, side * 1.02],
                    [0.14, height + 0.25, 0.06],
                    DARK,
                );
                self.panel([x, 1.25, side * 1.06], [0.18, 0.16, 0.04], STEEL);
            }
        }
    }

    // Heavy crawler with four articulated pods and a hexagonal power core.
    fn titan(&mut self, paint: u32, light: u32) {
        self.panel([0., 0.66, 0.], [3.6, 0.72, 2.32], DARK);
        self.panel([-0.1, 1.15, 0.], [3.44, 0.55, 1.96], paint);
        self.panel([1.55, 1.13, 0.], [0.44, 0.34, 1.46], GLASS);
        self.plate(
            vec3(1.4, 1.34, 0.),
            vec3(0.69, 0.19, 1.42),
            Quat::from_rotation_z(-0.34),
            GUNMETAL,
        );
        self.panel([1.79, 1.18, 0.], [0.09, 0.13, 0.81], light);
        for x in [-1.61, -1.39, -1.17] {
            self.panel([x, 1.46, 0.], [0.105, 0.08, 1.43], DARK);
        }
        for side in [-1., 1.] {
            self.plate(
                vec3(0.45, 1.89, side * 0.28),
                vec3(0.95, 0.22, 0.33),
                Quat::from_rotation_y(side * 0.41),
                GUNMETAL,
            );
            self.panel([-0.69, 1.82, 0.62 * side], [0.34, 0.21, 0.31], BONE);
        }
        for side in [-1., 1.] {
            for x in [-0.98, 0.98] {
                self.panel([x, 0.53, side * 1.19], [1.78, 0.95, 0.79], DARK);
                self.panel([x, 1., side * 1.19], [1.53, 0.44, 0.72], paint);
                self.panel([x, 1.24, side * 1.2], [0.31, 0.05, 0.7], BONE);
                for dx in [-0.47, 0., 0.47] {
                    self.panel([x + dx, 0.48, side * 1.59], [0.21, 0.61, 0.06], STEEL);
                }
            }
            self.panel([1.83, 1., side * 1.16], [0.07, 0.21, 0.42], BONE);
        }
        for (radius, y, color) in [
            (1.07, 1.45, DARK),
            (0.93, 1.59, paint),
            (0.65, 1.71, STEEL),
            (0.46, 1.8, light),
        ] {
            self.add(
                Cylinder::new(radius, 0.19).mesh().resolution(6).build(),
                Transform::from_xyz(-0.16, y, 0.),
                color,
            );
        }
    }
}

pub(super) struct Parts {
    pub body: Mesh,
    pub mount: Option<Mesh>,
    pub barrel: Option<Mesh>,
}

pub(super) fn soldier(
    team: usize,
    leader: bool,
    jump: bool,
    stride: Option<f32>,
    crouch: f32,
) -> Mesh {
    let mut hull = Hull::default();
    hull.soldiers(
        [0x269fff, 0xfa481d][team],
        [AZURE, EMBER][team],
        stride,
        crouch,
        jump,
        [(0., 0., leader)],
    );
    hull.0.unwrap()
}

pub(super) fn parts(team: usize, kind: Kind, stride: Option<f32>) -> Parts {
    painted_parts(
        kind,
        stride,
        [0x269fff, 0xfa481d][team],
        [AZURE, EMBER][team],
    )
}

/// Preview colours identify a faction before the player picks a team.
pub(super) fn preview(faction: usize, kind: Kind, troops: u32) -> Mesh {
    let (paint, light) = [(0x26bc97, 0x9effdc), (0xe29b33, 0xffda90)][faction];
    if kind.squad() {
        let mut hull = Hull::default();
        let across = troops.min(3);
        // Keep the rows staggered so the rear rank is visible during the turn.
        let positions = (0..troops).map(|i| {
            let row = i / across;
            let width = (troops - row * across).min(across);
            let x = -1.38 * row as f32;
            let z = (i % across) as f32 - (width - 1) as f32 / 2.;
            (x, z * 1.32 + (row % 2) as f32 * 0.34, i == 0)
        });
        hull.soldiers(paint, light, None, 0., kind == Kind::JumpSquad, positions);
        hull.0.unwrap()
    } else {
        painted_parts(kind, None, paint, light).assembled()
    }
}

fn painted_parts(kind: Kind, stride: Option<f32>, paint: u32, light: u32) -> Parts {
    let mut hull = Hull::default();
    let mut mount = Hull::default();
    let mut barrel = Hull::default();
    match kind {
        Kind::Scout => hull.scout(paint, light),
        Kind::Guard => hull.guard(paint),
        Kind::SupplyTruck => hull.supply_truck(paint, light),
        Kind::Carrier => hull.carrier(paint, light),
        Kind::Titan
        | Kind::BastionCommand
        | Kind::BastionHunter
        | Kind::BastionRotary
        | Kind::BastionSiege
        | Kind::Behemoth
        | Kind::Hunter
        | Kind::HunterCommand
        | Kind::HunterLaser
        | Kind::MissileTank => {
            return tanks::build(kind, paint, light);
        }
        Kind::Bike => hull.bike(paint, light),
        Kind::Squad | Kind::JumpSquad => hull.soldiers(
            paint,
            light,
            stride,
            0.,
            kind == Kind::JumpSquad,
            [(0., 0., true)],
        ),
        Kind::Walker => hull.walker(paint, light, stride),
        Kind::Towed | Kind::TrackedAA | Kind::FieldGun => {
            let base = if kind != Kind::TrackedAA {
                hull.panel([0., 0.54, 0.], [1.92, 0.42, 1.3], paint);
                hull.panel([-1.42, 0.48, 0.], [1.58, 0.15, 0.2], STEEL);
                for side in [-1., 1.] {
                    hull.add(
                        Cylinder::new(0.46, 0.3).mesh().resolution(12).build(),
                        Transform::from_xyz(0., 0.46, side * 0.81)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        DARK,
                    );
                    hull.panel([-0.47, 0.57, side * 0.98], [0.4, 0.18, 0.06], light);
                }
                0.8
            } else {
                hull.carrier(paint, light);
                1.82
            };
            hull.collar(vec3(0., base, 0.), 0.67, 0.28, GUNMETAL);
            mount.panel([0., base + 0.3, 0.], [1.05, 0.55, 1.01], paint);
            if kind == Kind::FieldGun {
                // Axle and drawbar are fixed. The shield traverses with the
                // breech, while the single tube recoils on its own slide.
                mount.panel([0.39, 1.29, 0.], [0.12, 1.05, 1.85], paint);
                mount.panel([0.42, 1.79, 0.], [0.14, 0.08, 1.78], light);
                mount.panel([0., 1.39, 0.], [1.24, 0.45, 0.61], GUNMETAL);
                let rise = Quat::from_rotation_z(0.2);
                barrel.plate(vec3(1.5, 1.7, 0.), vec3(2.88, 0.22, 0.22), rise, STEEL);
                barrel.plate(vec3(2.85, 1.97, 0.), vec3(0.43, 0.32, 0.32), rise, DARK);
            } else {
                for side in [-1., 1.] {
                    barrel.plate(
                        vec3(0.67, base + 0.84, side * 0.34),
                        vec3(1.88, 0.17, 0.19),
                        Quat::from_rotation_z(0.6),
                        STEEL,
                    );
                }
            }
        }
        Kind::Radar => {
            hull.guard(paint);
            hull.collar(vec3(-0.4, 2., 0.), 0.22, 1.12, STEEL);
            let tilt = Quat::from_rotation_z(0.28);
            let centre = vec3(-0.4, 2.87, 0.);
            mount.plate(centre, vec3(0.27, 1.19, 3.22), tilt, paint);
            for n in -3..=3 {
                mount.plate(
                    centre + tilt * vec3(0.15, 0., n as f32 * 0.42),
                    vec3(0.09, 0.92, 0.33),
                    tilt,
                    if n == 0 { light } else { GLASS },
                );
            }
        }
        Kind::Array => {
            hull.guard(paint);
            hull.collar(vec3(-0.46, 1.73, 0.), 0.81, 0.35, GUNMETAL);
            for side in [-1., 1.] {
                let q = vec3(-0.43, 2.32, 1.05 * side);
                let bank = Quat::from_rotation_x(side * 0.53);
                hull.plate(q, vec3(1.9, 0.38, 1.29), bank, paint);
                for x in [-0.67, -0.29, 0.09, 0.47] {
                    hull.plate(
                        q + bank * vec3(x, 0.2, 0.),
                        vec3(0.19, 0.06, 1.),
                        bank,
                        DARK,
                    );
                }
                hull.plate(
                    q + bank * vec3(0.77, 0.2, 0.),
                    vec3(0.087, 0.06, 1.),
                    bank,
                    light,
                );
            }
            hull.collar(vec3(-0.42, 2.3, 0.), 0.29, 0.81, DARK);
            hull.collar(vec3(-0.42, 2.8, 0.), 0.25, 0.16, light);
        }
        Kind::Battery => {
            hull.titan(paint, light);
            for side in [-1., 1.] {
                let pod = vec3(0.1, 2.1, 0.64 * side);
                let slope = Quat::from_rotation_z(0.42);
                mount.plate(pod, vec3(2.91, 0.89, 0.93), slope, GUNMETAL);
                mount.plate(
                    pod + slope * vec3(0., 0.4, 0.),
                    vec3(2.29, 0.25, 1.04),
                    slope,
                    paint,
                );
                mount.plate(
                    pod + slope * vec3(1.47, 0., 0.),
                    vec3(0.16, 0.61, 0.61),
                    slope,
                    light,
                );
                for x in [-0.82, -0.53, 0.74] {
                    mount.plate(
                        pod + slope * vec3(x, 0.53, 0.),
                        vec3(0.14, 0.04, 0.99),
                        slope,
                        BONE,
                    );
                }
            }
        }
        Kind::Lift | Kind::Jet => {
            hull.scout(paint, light);
            hull.panel([-1.85, 0.94, 0.], [2.2, 0.22, 0.35], STEEL);
            hull.panel([-2.78, 1.14, 0.], [0.38, 0.65, 1.5], paint);
            if matches!(kind, Kind::Lift) {
                hull.panel([0., 1.64, 0.], [0.2, 0.74, 0.2], DARK);
                for size in [[0.14, 0.06, 5.0], [4.5, 0.06, 0.14]] {
                    mount.panel([0., 1.98, 0.], size, DARK);
                }
            } else {
                for side in [-1., 1.] {
                    hull.add(
                        Cuboid::new(1.1, 0.17, 2.76).into(),
                        Transform::from_xyz(-0.58, 0.81, side * 1.7)
                            .with_rotation(Quat::from_rotation_y(-side * 0.52)),
                        paint,
                    );
                    hull.plate(
                        vec3(-0.78, 0.93, side * 2.02),
                        vec3(0.41, 0.14, 1.98),
                        Quat::from_rotation_y(-side * 0.52),
                        BONE,
                    );
                    hull.plate(
                        vec3(-1.19, 1.1, side * 0.88),
                        vec3(1.27, 0.53, 0.51),
                        Quat::from_rotation_y(0.),
                        GUNMETAL,
                    );
                    hull.panel([-1.86, 1.1, side * 0.88], [0.18, 0.4, 0.39], light);
                }
            }
        }
        Kind::Base => {
            hull.panel([0., 0.12, 0.], [5.6, 0.24, 4.6], DARK);
            hull.panel([-0.8, 0.96, 0.], [3.2, 1.5, 3.6], STEEL);
            hull.panel([-0.8, 1.76, 0.], [3.4, 0.16, 3.8], paint);
            for x in [-1.32, -0.28] {
                hull.panel([x, 1.86, 0.], [0.42, 0.08, 1.88], BONE);
            }
            for z in [-1.45, 1.45] {
                hull.panel([1.85, 0.8, z], [1.4, 1.2, 1.2], GUNMETAL);
                hull.panel([1.85, 1.42, z], [1.45, 0.14, 1.26], paint);
            }
            hull.panel([-2.25, 2., -1.65], [0.11, 4., 0.11], DARK);
            hull.panel([-2.25, 4., -1.65], [0.25; 3], light);
        }
        Kind::Support => {
            hull.guard(paint);
            hull.panel([-0.82, 1.87, 0.], [1.54, 0.61, 1.57], STEEL);
            for x in [-1.16, -0.48] {
                hull.panel([x, 2.19, 0.], [0.24, 0.1, 1.32], light);
            }
        }
    }
    Parts {
        body: hull.0.expect("each class has a chassis"),
        mount: mount.0,
        barrel: barrel.0,
    }
}

#[cfg(test)]
pub(super) fn model(team: usize, kind: Kind) -> Mesh {
    parts(team, kind, None).assembled()
}

impl Parts {
    fn assembled(mut self) -> Mesh {
        for part in [self.mount, self.barrel].into_iter().flatten() {
            self.body
                .merge(&part)
                .expect("compatible articulated meshes");
        }
        self.body
    }
}

/// Earthworks face +X like all other miniatures. Their garrison can change
/// sides, so the masonry remains neutral and the occupancy band supplies tint.
pub(super) fn earthwork(heavy: bool, ruined: bool) -> Mesh {
    let mut wall = Hull::default();
    let stone = 0x958878;
    let sand = 0xc6ae89;
    let reach = if heavy { 3.42 } else { 2.01 };
    wall.panel([0., -0.15, 0.], [reach, 0.39, 3.94], 0x453d39);
    if ruined {
        for (x, z, y, angle) in [
            (0.26, -1.45, 0.21, -0.23),
            (-0.23, -1.07, 0.16, 0.37),
            (0.11, -0.71, 0.27, 0.7),
            (-0.19, -0.18, 0.25, -0.42),
            (0.24, 0.17, 0.19, 0.14),
            (-0.15, 0.68, 0.11, 0.51),
            (0.34, 1.06, 0.22, 0.18),
            (-0.28, 1.56, 0.16, -0.67),
        ] {
            wall.plate(
                vec3(x * reach, y * 0.5, z),
                vec3(reach * 0.39, y * 1.28, 0.47),
                Quat::from_rotation_y(angle),
                if x < 0. { GUNMETAL } else { stone },
            );
        }
    } else if heavy {
        wall.panel([0., 0.54, 0.], [3.18, 1.14, 3.59], GUNMETAL);
        wall.panel([0., 1.28, 0.], [2.97, 0.59, 3.41], DARK);
        wall.panel([0., 1.66, 0.], [3.43, 0.38, 3.83], stone);
        wall.panel([0., 1.9, 0.], [3.23, 0.17, 3.55], GUNMETAL);
        for side in [-1., 1.] {
            wall.panel([1.5, 1.34, 0.79 * side], [0.03, 0.14, 0.85], EMBER);
            wall.panel([-1.22, 2., 1.1 * side], [0.41, 0.11, 1.18], STEEL);
            wall.plate(
                vec3(1.22, 0.62, 1.57 * side),
                vec3(0.62, 1.52, 0.63),
                Quat::from_rotation_z(0.23),
                stone,
            );
        }
        wall.collar(vec3(-0.41, 2.04, 0.), 0.7, 0.15, DARK);
        wall.collar(vec3(-0.41, 2.13, 0.), 0.56, 0.14, STEEL);
    } else {
        // Staggered earth bags and a low, open rear ramp.
        wall.panel([0.22, 0.11, 0.], [1.4, 0.2, 3.57], DARK);
        for i in 0..6 {
            let z = i as f32 * 0.63 - 1.58;
            wall.panel([0.72, 0.28, z], [0.65, 0.52, 0.6], stone);
            wall.panel([0.68, 0.67, z], [0.55, 0.34, 0.59], sand);
            wall.panel([-0.53, 0.19, z], [0.33, 0.27, 0.59], 0x766152);
        }
        for side in [-1., 1.] {
            wall.panel([-0.23, 0.34, side * 1.77], [1.15, 0.71, 0.39], stone);
            wall.panel([0., 0.76, side * 1.81], [1.15, 0.19, 0.42], sand);
            wall.panel([0.43, 0.51, side * 1.16], [0.12, 1.14, 0.19], GUNMETAL);
            wall.panel([0.43, 1.11, side * 1.16], [0.16, 0.12, 0.17], EMBER);
        }
    }
    wall.0.expect("every earthwork has a footing")
}

#[test]
fn fortifications_keep_their_frontage_after_destruction() {
    for heavy in [false, true] {
        let intact = earthwork(heavy, false);
        let ruined = earthwork(heavy, true);
        let extent = |mesh: &Mesh| {
            let points = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            points
                .iter()
                .map(|p| Vec3::from(*p).abs())
                .fold(Vec3::ZERO, Vec3::max)
        };
        let [a, b] = [&intact, &ruined].map(extent);
        assert!(b.y < a.y * 0.5);
        assert!((b.z - a.z).abs() < 0.5);
        assert!(a.z >= a.x);
    }
}

#[test]
fn tracked_wheeled_and_dismounted_infantry_do_not_share_models() {
    let kind = |id: &str| {
        classify(
            isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap(),
        )
    };
    let tracked = kind("sdf_centurion_apc");
    let wheeled = kind("sdf_wheeled_apc_mk1");
    let squad = kind("sdf_trooper");
    assert_ne!(tracked, wheeled);
    assert_ne!(tracked, squad);
    assert_ne!(wheeled, squad);
}

#[test]
fn resupply_truck_has_a_distinct_long_cargo_bed() {
    let units = &isle_rules::catalog::catalog().units;
    let truck = classify(units.iter().find(|d| d.id == "support_truck").unwrap());
    assert!(
        units
            .iter()
            .filter(|d| d.supply_radius() == 0.)
            .all(|d| classify(d) != truck)
    );
    let mesh = model(0, truck);
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(points.iter().any(|p| p[0] < -2. && p[1] > 1.5));
}

#[test]
fn logistics_roof_stripes_leave_a_gap_in_the_middle() {
    for (kind, centre, roof) in [(Kind::Support, -0.82, 2.175), (Kind::Base, -0.8, 1.84)] {
        let mesh = model(0, kind);
        for face in mesh.triangles().unwrap() {
            if face.vertices.iter().all(|v| v.y > roof + 0.001) {
                assert!(
                    face.vertices.iter().all(|v| v.x < centre)
                        || face.vertices.iter().all(|v| v.x > centre),
                    "{kind:?} has a panel bridging the roof stripes"
                );
            }
        }
    }
}

#[test]
fn every_battlefield_role_has_a_distinct_silhouette() {
    // Separate variants also need distinguishable geometry.
    let meshes: Vec<_> = KINDS.iter().map(|kind| model(0, *kind)).collect();
    let mut signatures = std::collections::HashSet::new();
    for mesh in meshes {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        signatures.insert(points.get_bytes().to_vec());
    }
    assert_eq!(signatures.len(), KINDS.len());
}

#[test]
fn each_team_can_render_all_chassis_as_single_meshes() {
    for team in 0..2 {
        for (index, kind) in KINDS.into_iter().enumerate() {
            assert_eq!(index, kind as usize);
            let mesh = model(team, kind);
            let count = mesh.count_vertices();
            assert!(count > 0);
            assert!(mesh.attributes().all(|(_, data)| data.len() == count));
            assert!(mesh.indices().unwrap().iter().all(|i| i < count));
        }
    }
}

#[test]
fn chassis_and_infantry_dimensions_use_the_same_metre_as_the_map() {
    for kind in KINDS {
        let body = model(0, kind);
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &p in points {
            lo = lo.min(p.into());
            hi = hi.max(p.into());
        }
        let size = (hi - lo) * kind.metres();
        println!(
            "{kind:?} length {:.2} m, height {:.2} m, width {:.2} m",
            size.x, size.y, size.z
        );
        assert!(size.is_finite());
        match kind {
            Kind::Squad => {
                assert!((1.7..=2.1).contains(&size.y));
                assert!(
                    size.z < 1.4,
                    "each independently placed soldier needs a single body"
                );
            }
            Kind::Bike => assert!((2.8..=3.2).contains(&size.x) && size.y < 2.),
            Kind::JumpSquad => assert!((1.9..=2.3).contains(&size.y) && size.z < 1.9),
            Kind::Walker => assert!((6.0..=10.).contains(&size.y)),
            Kind::Behemoth => assert!((53.0..=59.).contains(&size.x)),
            Kind::BastionHunter => assert!((15.0..=16.).contains(&size.x)),
            Kind::Lift | Kind::Jet => assert!((15.0..=30.).contains(&size.max_element())),
            _ => assert!((6.0..=14.).contains(&size.max_element())),
        }
    }
}

#[test]
fn air_defence_models_distinguish_towed_tracked_radar_and_foot_units() {
    let class = |id: &str| {
        classify(
            isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap(),
        )
    };
    assert_eq!(class("sdf_manpads"), Kind::Squad);
    let variants = [
        "sdf_skywatch",
        "sdf_skysweeper",
        "sdf_horizon",
        "sdf_cloudguard",
    ]
    .map(class);
    for (i, k) in variants.iter().enumerate() {
        assert!(!variants[..i].contains(k));
    }
}

#[test]
fn behemoth_has_its_own_hull_at_four_times_bastion_scale() {
    let hull = |id: &str| {
        let unit = isle_rules::catalog::catalog()
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap();
        let kind = classify(unit);
        let mesh = parts(0, kind, None).body;
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &p in positions.as_float3().unwrap() {
            lo = lo.min(p.into());
            hi = hi.max(p.into());
        }
        (positions.get_bytes().to_vec(), (hi - lo) * kind.metres())
    };
    let (standard, size) = hull("sdf_bastion_mbt");
    let (heavy, giant) = hull("sdf_behemoth");
    assert!(heavy != standard, "Behemoth still shares the Bastion hull");
    for factor in (giant / size).xz().to_array() {
        assert!((3.8..=4.2).contains(&factor), "{factor}x");
    }
}

#[test]
fn tank_variants_have_distinct_armoury_models() {
    let mut seen = std::collections::HashSet::new();
    for id in [
        "sdf_bastion_mbt",
        "sdf_bastion_commander",
        "sdf_bastion_mbt_hunter",
        "sdf_bastion_mbt_rotary",
        "sdf_bastion_mbt_siege",
        "sdf_behemoth",
        "vanguard_hunter_tank",
        "vanguard_hunter_command",
        "vanguard_hunter_tank_laser",
        "vanguard_missile_tank",
    ] {
        let unit = isle_rules::catalog::catalog()
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap();
        let mesh = preview(0, classify(unit), 1);
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        assert!(
            seen.insert(positions.get_bytes().to_vec()),
            "{id} repeats another tank"
        );
    }
}

#[test]
fn tank_has_a_barrel_ahead_of_the_chassis() {
    let mesh = model(0, Kind::Titan);
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(
        points.iter().any(|p| p[0] > 2.5 && p[1] > 1.85),
        "the main gun should extend past the tracks"
    );
}

#[test]
fn suppression_poses_lower_the_helmets_and_keep_both_feet_planted() {
    let mut last = f32::INFINITY;
    for i in 0..=super::CROUCH_STEPS {
        let m = soldier(0, false, false, None, i as f32 / super::CROUCH_STEPS as f32);
        let vertices = m
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let height = vertices.iter().map(|p| p[1]).fold(0., f32::max);
        assert!(height < last);
        assert!(
            vertices
                .iter()
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min)
                .abs()
                < 0.001
        );
        last = height;
    }
    assert!(last < 1.25);
}

#[test]
fn gait_frames_alternate_grounded_feet_and_keep_the_original_height_range() {
    for kind in [Kind::Walker, Kind::Squad] {
        let mut distinct = std::collections::HashSet::new();
        for i in 0..super::STEPS {
            let phase = std::f32::consts::TAU * i as f32 / super::STEPS as f32;
            let mesh = parts(0, kind, Some(phase)).body;
            let vertices = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            let points = vertices.as_float3().unwrap();
            let min = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            assert!(min.abs() < 0.001, "{kind:?} must stay on the ground");
            assert!(points.iter().flatten().all(|v| v.is_finite()));
            distinct.insert(vertices.get_bytes().to_vec());
        }
        assert_eq!(distinct.len(), super::STEPS);
    }
}

/// Engine, flatbed and enclosed troop car. Coordinates here are in metres.
pub(super) fn rolling_stock(team: usize) -> [Mesh; 3] {
    let (paint, light) = [(0x2673ae, AZURE), (0xb4452c, EMBER)][team];
    std::array::from_fn(|part| {
        let mut h = Hull::default();
        h.panel([0., 1.32, 0.], [19.2, 0.65, 5.6], GUNMETAL);
        h.panel([0., 1.1, 0.], [20.4, 0.4, 1.2], DARK);
        for side in [-1., 1.] {
            h.panel([0., 1.63, side * 2.8], [19., 0.36, 0.12], paint);
            for axle in [-6.5, 6.5] {
                h.panel([axle, 0.72, side * 1.9], [4.9, 0.63, 0.86], DARK);
                for x in [axle - 1.35, axle + 1.35] {
                    h.add(
                        Cylinder::new(0.72, 0.46).mesh().resolution(10).build(),
                        Transform::from_xyz(x, 0.72, side * 2.25)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        STEEL,
                    );
                }
            }
        }
        match part {
            0 => {
                h.panel([-1., 2.94, 0.], [16., 2.8, 4.85], paint);
                h.panel([-3., 4.39, 0.], [11.96, 0.46, 4.63], GUNMETAL);
                h.panel([4.9, 4.31, 0.], [4.9, 2.86, 5.14], STEEL);
                h.panel([4.9, 5.86, 0.], [5.36, 0.34, 5.5], paint);
                h.panel([7.5, 2.46, 0.], [2.9, 1.7, 4.8], GUNMETAL);
                h.panel([9., 2.4, 0.], [0.26, 0.54, 4.7], light);
                for side in [-1., 1.] {
                    h.panel([7.4, 4.65, side * 1.18], [0.18, 1.35, 2.1], GLASS);
                    h.panel([5.64, 4.75, side * 2.59], [2.72, 1.12, 0.15], GLASS);
                    h.panel([7.55, 5.59, side * 1.58], [0.3, 0.43, 0.86], BONE);
                    h.panel([-3.2, 2.13, side * 2.45], [11.3, 0.28, 0.15], light);
                    for n in 0..10 {
                        h.panel(
                            [-8. + n as f32 * 0.81, 3.56, side * 2.46],
                            [0.47, 1.2, 0.16],
                            DARK,
                        );
                    }
                }
                for x in [-6.3, -2.7] {
                    h.collar(vec3(x, 4.69, 0.), 1.47, 0.22, STEEL);
                    h.collar(vec3(x, 4.85, 0.), 1.18, 0.19, DARK);
                }
                h.panel([0.5, 4.87, 0.], [1.7, 0.8, 2.44], DARK);
            }
            1 => {
                for x in [-9., 9.] {
                    h.panel([x, 1.92, 0.], [0.46, 0.7, 5.33], STEEL);
                }
            }
            _ => {
                h.panel([0., 3.27, 0.], [18.6, 3.5, 5.], STEEL);
                h.panel([0., 5.09, 0.], [18.8, 0.38, 5.18], GUNMETAL);
                for side in [-1., 1.] {
                    h.panel([0., 3.98, side * 2.53], [18.55, 1.25, 0.15], paint);
                    for n in 0..8 {
                        h.panel(
                            [n as f32 * 2.25 - 7.88, 4., side * 2.65],
                            [1.55, 0.74, 0.16],
                            GLASS,
                        );
                    }
                }
            }
        }
        h.0.unwrap()
    })
}
