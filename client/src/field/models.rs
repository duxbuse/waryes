//! One vertex-coloured mesh per chassis and team. Pieces of the same kind
//! share geometry even when a reinforcement takes a different slot.
use bevy::prelude::*;
use isle_rules::catalog::UnitType;
use std::f32::consts::FRAC_PI_2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Scout,
    Guard,
    Titan,
    Squad,
    Lift,
    Jet,
    Support,
    Array,
    Battery,
    Walker,
    Carrier,
}
pub(super) const KINDS: [Kind; 11] = [
    Kind::Scout,
    Kind::Guard,
    Kind::Titan,
    Kind::Squad,
    Kind::Lift,
    Kind::Jet,
    Kind::Support,
    Kind::Array,
    Kind::Battery,
    Kind::Walker,
    Kind::Carrier,
];

impl Kind {
    /// Metres per local mesh unit. Hulls share modelling conventions, but a
    /// squad's helmet height and a crawler's wheelbase are different rulers.
    pub(super) fn metres(self) -> f32 {
        match self {
            Self::Squad => 1.2,
            Self::Scout => 2.1,
            Self::Guard | Self::Carrier => 2.4,
            Self::Walker | Self::Support | Self::Array => 2.6,
            Self::Battery | Self::Titan => 3.,
            Self::Lift => 3.8,
            Self::Jet => 4.2,
        }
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
        "HEL" => Kind::Lift,
        "AIR" => Kind::Jet,
        "LOG" => Kind::Support,
        "AA" => Kind::Array,
        "ART" => Kind::Battery,
        _ if data.id.contains("_walker") || data.id.starts_with("vanguard_exo_armor") => {
            Kind::Walker
        }
        _ if data.id.starts_with("sdf_centurion") || data.id.starts_with("vanguard_heavy_ifv") => {
            Kind::Carrier
        }
        _ if data.capacity > 0 => Kind::Guard,
        "REC" => Kind::Scout,
        "TNK" => Kind::Titan,
        "INF" if data.can_be_transported => Kind::Squad,
        _ => Kind::Scout,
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

impl Hull {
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

    // A line of armoured wardens. Separate knee, foot and shoulder plates
    // make their stance legible from the overhead camera.
    fn squad(&mut self, paint: u32, light: u32) {
        for (i, (x, z)) in [
            (1.31, 0.),
            (0.18, -0.79),
            (0.09, 0.81),
            (-1.21, -1.17),
            (-1.15, 1.15),
        ]
        .into_iter()
        .enumerate()
        {
            let origin = vec3(x, 0., z);
            let advance = if i % 2 == 0 { -1. } else { 1. };
            for side in [-1., 1.] {
                let foot = origin + vec3(0.11 * advance * side, 0., side * 0.18);
                self.panel(
                    (foot + vec3(0.06, 0.1, 0.)).into(),
                    [0.39, 0.20, 0.22],
                    DARK,
                );
                self.plate(
                    foot + vec3(0., 0.38, 0.),
                    vec3(0.26, 0.48, 0.22),
                    Quat::from_rotation_z(0.21 * side * advance),
                    GUNMETAL,
                );
                self.panel(
                    (foot + vec3(0.14, 0.40, 0.)).into(),
                    [0.1, 0.17, 0.21],
                    STEEL,
                );
                let arm = origin + vec3(0., 1., 0.37 * side);
                self.plate(
                    arm,
                    vec3(0.44, 0.34, 0.26),
                    Quat::from_rotation_x(-side * 0.29),
                    paint,
                );
                self.panel(
                    (arm + vec3(0.07, 0.18, 0.)).into(),
                    [0.09, 0.055, 0.24],
                    if i == 0 { BONE } else { STEEL },
                );
                self.plate(
                    arm + vec3(0.17, -0.25, 0.),
                    vec3(0.54, 0.21, 0.20),
                    Quat::from_rotation_z(0.15),
                    GUNMETAL,
                );
            }
            self.collar(origin + Vec3::Y * 0.67, 0.27, 0.17, DARK);
            self.panel([x, 0.94, z], [0.48, 0.51, 0.59], paint);
            self.panel([x - 0.29, 0.95, z], [0.22, 0.55, 0.58], DARK);
            self.panel([x - 0.3, 1.24, z], [0.18, 0.075, 0.38], STEEL);
            let helm = origin + vec3(0.09, 1.38, 0.);
            self.collar(helm, 0.26, 0.40, if i == 0 { BONE } else { paint });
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

    fn walker(&mut self, paint: u32, light: u32) {
        for side in [-1., 1.] {
            let foot = vec3(side * 0.41, 0., side * 0.84);
            self.panel((foot + Vec3::Y * 0.17).into(), [1.25, 0.34, 0.75], DARK);
            self.panel(
                (foot + vec3(0.13, 0.34, 0.)).into(),
                [0.91, 0.23, 0.77],
                STEEL,
            );
            self.plate(
                foot + vec3(0.04, 0.78, 0.),
                vec3(0.48, 1.07, 0.56),
                Quat::from_rotation_z(-0.33),
                GUNMETAL,
            );
            self.panel(
                (foot + vec3(0.3, 1.06, 0.)).into(),
                [0.65, 0.43, 0.77],
                paint,
            );
            self.plate(
                foot + vec3(0., 1.46, 0.),
                vec3(0.52, 0.83, 0.47),
                Quat::from_rotation_z(side * 0.75),
                DARK,
            );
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

pub(super) fn model(team: usize, kind: Kind) -> Mesh {
    let paint = [0x269fff, 0xfa481d][team];
    let light = [AZURE, EMBER][team];
    let mut hull = Hull::default();
    match kind {
        Kind::Scout => hull.scout(paint, light),
        Kind::Guard => hull.guard(paint),
        Kind::Carrier => hull.carrier(paint, light),
        Kind::Titan => hull.titan(paint, light),
        Kind::Squad => hull.squad(paint, light),
        Kind::Walker => hull.walker(paint, light),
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
                hull.plate(pod, vec3(2.91, 0.89, 0.93), slope, GUNMETAL);
                hull.plate(
                    pod + slope * vec3(0., 0.4, 0.),
                    vec3(2.29, 0.25, 1.04),
                    slope,
                    paint,
                );
                hull.plate(
                    pod + slope * vec3(1.47, 0., 0.),
                    vec3(0.16, 0.61, 0.61),
                    slope,
                    light,
                );
                for x in [-0.82, -0.53, 0.74] {
                    hull.plate(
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
                    hull.panel([0., 1.98, 0.], size, DARK);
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
        Kind::Support => {
            hull.guard(paint);
            hull.panel([-0.82, 1.87, 0.], [1.54, 0.61, 1.57], STEEL);
            hull.panel([-0.82, 2.19, 0.], [1.24, 0.1, 0.31], light);
            hull.panel([-0.82, 2.19, 0.], [0.31, 0.1, 1.32], light);
        }
    }
    hull.0.expect("each class has a chassis")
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
            Kind::Squad => assert!((1.7..=2.1).contains(&size.y)),
            Kind::Walker => assert!((6.0..=10.).contains(&size.y)),
            Kind::Lift | Kind::Jet => assert!((15.0..=30.).contains(&size.max_element())),
            _ => assert!((6.0..=14.).contains(&size.max_element())),
        }
    }
}
