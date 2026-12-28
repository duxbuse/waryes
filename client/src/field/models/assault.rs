//! Articulated infantry, the Kite jump pack and the Spur assault bike.
//! All poses are baked when the meshes are created.
use super::*;

#[test]
fn helmets_and_boot_soles_keep_infantry_scale() {
    let body = model(0, Kind::Squad);
    let positions = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let bounds = |include: &dyn Fn(&[f32; 3]) -> bool| {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for p in positions.iter().filter(|p| include(p)) {
            lo = lo.min((*p).into());
            hi = hi.max((*p).into());
        }
        (hi - lo) * Kind::Squad.metres()
    };
    let helmet = bounds(&|p| p[1] > 1.4);
    assert!((0.2..0.38).contains(&helmet.z), "{helmet:?}");
    for side in [-1., 1.] {
        let sole = bounds(&|p| p[1] < 0.001 && p[2] * side > 0.);
        assert!((0.23..0.37).contains(&sole.x) && sole.z < 0.21, "{sole:?}");
    }
}

#[test]
fn bike_lamps_flank_the_front_wheel() {
    let body = model(0, Kind::Bike);
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let bevy::mesh::VertexAttributeValues::Float32x4(colours) =
        body.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        unreachable!()
    };
    for side in [-1., 1.] {
        assert!(
            points
                .iter()
                .zip(colours)
                .any(|(p, c)| p[0] > 1. && p[2] * side > 0.168 && p[1] > 0.92 && c[2] > 3.)
        );
    }
}

#[test]
fn jump_pack_leaves_room_for_neighbouring_soldiers() {
    let body = model(0, Kind::JumpSquad);
    let positions = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(positions.iter().all(|p| p[2].abs() < 0.53));
}

#[test]
fn visor_wraps_around_both_sides_of_the_helmet() {
    for kind in [Kind::Squad, Kind::JumpSquad, Kind::Bike] {
        let mesh = model(0, kind);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(colours) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            unreachable!()
        };
        for side in [-1., 1.] {
            let visible = positions.iter().zip(normals).zip(colours).any(
                |(([x, y, z], [nx, _, nz]), colour)| {
                    *x > 0.1
                        && *y > 1.3
                        && z * side > 0.11
                        && *nx > 0.4
                        && nz * side > 0.4
                        && colour[if kind == Kind::Bike { 0 } else { 2 }] > 3.
                },
            );
            assert!(visible, "{kind:?} lacks a side-facing visor on side {side}");
        }
    }
}

// The intersection of two equal-radius spheres leaves one free axis.
// Bend towards the hint, perpendicular to the line between the joints.
fn hinge(a: Vec3, b: Vec3, length: f32, hint: Vec3) -> Vec3 {
    let half = (b - a) * 0.5;
    #[cfg(test)]
    assert!(
        half.length() <= length,
        "joint stretched from {length} to {}",
        half.length()
    );
    let radius = (length * length - half.length_squared()).max(0.).sqrt();
    a + half + hint.reject_from(half).normalize() * radius
}

#[test]
fn every_walking_and_crouching_pose_stays_in_reach() {
    for jump in [false, true] {
        for frame in 0..super::super::STEPS {
            let t = std::f32::consts::TAU * frame as f32 / super::super::STEPS as f32;
            let body = soldier(0, false, jump, Some(t), 0.);
            let points = body
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(points.iter().all(|p| p[1] >= -0.00001));
            assert!(points.iter().any(|p| p[1].abs() < 0.00001));
        }
        for frame in 0..=super::super::CROUCH_STEPS {
            let t = frame as f32 / super::super::CROUCH_STEPS as f32;
            let body = soldier(0, false, jump, None, t);
            let points = body
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            for side in [-1., 1.] {
                assert!(
                    points
                        .iter()
                        .any(|p| p[2] * side > 0. && p[1].abs() < 0.00001)
                );
            }
        }
    }
}

mod head;
mod kit;
mod plates;
pub(in crate::field) use head::head;
pub(in crate::field) use kit::{
    Harness, Kit, MORTAR_TILT, TUBE_SADDLE, arms, equipment, exhaust, fins, hose, mortar_round,
    offhand, pulse, stand,
};
pub(in crate::field) use plates::plates;

pub(in crate::field) fn paint(team: usize) -> (u32, u32) {
    (LIVERY[team], [AZURE, EMBER][team])
}

struct Posture {
    origin: Vec3,
    hips: Vec3,
    chest: Vec3,
    back: Quat,
    bend: f32,
    swing: f32,
    support: f32,
}

impl Posture {
    fn new(x: f32, z: f32, stride: Option<f32>, crouch: f32, jump: bool) -> Self {
        let bend = crouch.clamp(0., 1.);
        let swing = stride.map_or(0., f32::cos);
        let support = stride.map_or(0., f32::sin);
        let hips = vec3(
            x - 0.073 * bend,
            0.785 - 0.315 * bend + 0.052 * support.powi(2),
            z - 0.022 * support,
        );
        let lean = if stride.is_some() {
            0.278 - 0.037 * support * swing
        } else if jump {
            0.212
        } else {
            0.151
        };
        let shoulders = if jump {
            0.125 * swing
        } else {
            0.095 * swing - 0.103
        };
        let back = Quat::from_rotation_y(shoulders) * Quat::from_rotation_z(-lean - 0.39 * bend);
        let chest = hips + back * vec3(0., 0.36, 0.);
        Self {
            origin: vec3(x, 0., z),
            hips,
            chest,
            back,
            bend,
            swing,
            support,
        }
    }
}

pub(in crate::field) fn shoulders(stride: Option<f32>, crouch: f32, jump: bool) -> Transform {
    let pose = Posture::new(0., 0., stride, crouch, jump);
    Transform::from_translation(pose.chest + pose.back * Vec3::Y * 0.072).with_rotation(pose.back)
}

pub(in crate::field) fn body_mesh(
    (paint, light): (u32, u32),
    leader: bool,
    jump: bool,
    stride: Option<f32>,
    crouch: f32,
) -> Mesh {
    let mut body = Hull::default();
    let pose = Posture::new(0., 0., stride, crouch, jump);
    body.uniform(&pose, paint, light, None, jump, stride);
    if leader {
        for y in [0.085, 0.115] {
            body.plate(
                pose.chest + pose.back * vec3(0.156, y, 0.),
                vec3(0.022, 0.021, 0.103),
                pose.back,
                BONE,
            );
        }
    }
    body.0.unwrap()
}

impl Hull {
    // Cross-sections of a shaped shell, from sole to crown in local Y.
    // Each row sets height, fore/aft offset, depth, width and paint below it.
    pub(super) fn shell_sections(
        &mut self,
        p: Vec3,
        rotation: Quat,
        sections: &[(f32, f32, f32, f32, u32)],
    ) {
        let ring = |&(y, offset, depth, width, _): &(f32, f32, f32, f32, u32)| {
            [
                (1., 0.48),
                (1., -0.48),
                (0.48, -1.),
                (-0.48, -1.),
                (-1., -0.48),
                (-1., 0.48),
                (-0.48, 1.),
                (0.48, 1.),
            ]
            .map(|(x, z)| p + rotation * vec3(offset + x * depth * 0.5, y, z * width * 0.5))
        };
        let mut from = ring(&sections[0]);
        self.facets(
            (1..7).map(|i| [from[0], from[i + 1], from[i]]),
            sections[0].4,
        );
        for section in &sections[1..] {
            let to = ring(section);
            self.facets(
                (0..8).flat_map(|i| {
                    let j = (i + 1) % 8;
                    [[from[i], from[j], to[j]], [from[i], to[j], to[i]]]
                }),
                section.4,
            );
            from = to;
        }
        self.facets(
            (1..7).map(|i| [from[0], from[i], from[i + 1]]),
            sections.last().unwrap().4,
        );
    }

    pub(super) fn trooper(
        &mut self,
        paint: u32,
        light: u32,
        stride: Option<f32>,
        crouch: f32,
        jump: bool,
        (x, z, leader): (f32, f32, bool),
    ) {
        let pose = Posture::new(x, z, stride, crouch, jump);
        self.uniform(&pose, paint, light, Some(leader), jump, stride);
        let Posture {
            chest,
            back,
            swing,
            support,
            bend,
            ..
        } = pose;
        let trim = if leader { BONE } else { STEEL };
        let hands = if jump {
            let blade = chest + vec3(0.253 + 0.079 * swing, -0.238, 0.333);
            let pitch = 0.54 + 0.143 * swing;
            self.saw(blade, pitch, paint, light);
            let pistol = chest + vec3(0.39 - 0.059 * swing, -0.031, -0.223);
            let aim = Quat::from_rotation_y(-0.12) * Quat::from_rotation_z(-0.095 * swing);
            self.pistol(pistol, aim, paint);
            [(pistol, aim), (blade, Quat::from_rotation_z(pitch))]
        } else {
            let grip = chest + vec3(0.251, 0.011 + 0.051 * bend, 0.122);
            let aim = Quat::from_rotation_y(0.509 + swing * 0.047)
                * Quat::from_rotation_z(-0.19 + 0.22 * bend - 0.038 * support);
            self.rifle(grip, aim, paint, light);
            [
                (grip + aim * vec3(0.227, -0.049, -0.023), aim),
                (grip + aim * vec3(0., -0.088, 0.), aim),
            ]
        };
        for (side, (hand, turn)) in [-1., 1.].into_iter().zip(hands) {
            let shoulder = chest + back * vec3(0., 0.072, side * 0.222);
            let elbow = hinge(shoulder, hand, 0.256, vec3(-0.27, -1., 0.523 * side));
            self.sleeve([shoulder, elbow, hand], side, turn, paint, trim);
        }
    }

    fn uniform(
        &mut self,
        pose: &Posture,
        paint: u32,
        light: u32,
        leader: Option<bool>,
        jump: bool,
        stride: Option<f32>,
    ) {
        let Posture {
            chest,
            back,
            hips,
            bend,
            ..
        } = *pose;
        let (x, z) = (pose.origin.x, pose.origin.z);
        self.cuirass(chest, back, paint, light);
        if let Some(leader) = leader {
            let mut head = chest + back * vec3(0.06, 0.317, 0.);
            head.z = hips.z;
            self.helmet(head, if leader { BONE } else { paint }, light);
        }

        if jump {
            self.pack(chest, back, paint, light);
        }
        for side in [-1., 1.] {
            // Lower onto the right knee, toe of the trailing boot still
            // grounded. Airborne troops keep both knees tucked up instead.
            let kneel = if jump {
                0.
            } else {
                ((bend - 0.2) * 1.25).max(0.)
            };
            let trailing = if side > 0. { kneel } else { 0. };
            // 0.56 units per half-cycle matches the 1.344 m walking cadence.
            // Pivot on the heel at touchdown and the toe at push-off.
            let (forward, lift) = step(stride, -side);
            let ground = vec3(
                x + forward * HALF_STEP - side * kneel * 0.332,
                lift * 0.139,
                z + side * (0.125 + 0.039 * bend),
            );
            let yaw = Quat::from_rotation_y(-side * (0.105 + 0.24 * bend));
            let roll = 0.52 * (forward - 0.78).max(0.)
                - 1.18 * (-forward - 0.62).max(0.)
                - (0.411 - 0.398 * forward) * lift
                - 1.212 * trailing;
            let boot = yaw * Quat::from_rotation_z(roll);
            let pivot = Vec3::X * if roll < 0. { 0.18 } else { -0.08 };
            let sole = ground + yaw * pivot - boot * pivot;
            self.boot(sole, boot);
            let ankle = sole + boot * Vec3::Y * 0.1;
            let hip = hips + vec3(0.031 * forward, 0., side * 0.094);
            let knee = hinge(
                hip,
                ankle,
                0.374,
                vec3(1., 0., side * (0.089 + 0.545 * bend)),
            )
            .lerp(vec3(x + 0.018, 0.125, z + 0.177), trailing);
            self.greaves([hip, knee, ankle], side, paint);
        }
    }

    fn helmet(&mut self, p: Vec3, shell: u32, light: u32) {
        let tilt = Quat::from_rotation_z(-0.083);
        self.shell_sections(
            p,
            tilt,
            &[
                (-0.112, 0.009, 0.179, 0.155, DARK),
                (-0.047, -0.008, 0.247, 0.218, GUNMETAL),
                (0.042, -0.003, 0.259, 0.225, DARK),
                (0.053, 0.008, 0.292, 0.243, DARK),
                (0.109, -0.011, 0.233, 0.207, shell),
                (0.139, -0.021, 0.142, 0.128, shell),
            ],
        );
        // The folded visor occupies just the forward three faces.
        let rim = |h: f32, x: f32, width: f32| {
            [(-0.067, width), (0., 0.054), (0., -0.054), (-0.067, -width)]
                .map(|(dx, z)| p + tilt * vec3(x + dx, h, z))
        };
        let band = |low: [Vec3; 4], high: [Vec3; 4]| {
            (0..3).flat_map(move |i| {
                let j = i + 1;
                [[low[i], low[j], high[j]], [low[i], high[j], high[i]]]
            })
        };
        let low = rim(-0.015, 0.132, 0.114);
        let high = rim(0.029, 0.145, 0.117);
        self.facets(band(low, high), light);
        self.facets(
            band(rim(-0.042, 0.116, 0.107), low).chain(band(high, rim(0.052, 0.148, 0.12))),
            GLASS,
        );
        self.shell_sections(
            p,
            tilt,
            &[
                (-0.116, 0.086, 0.064, 0.097, GUNMETAL),
                (-0.064, 0.094, 0.087, 0.151, shell),
                (-0.037, 0.093, 0.061, 0.114, GUNMETAL),
            ],
        );
        self.plate(
            p + tilt * vec3(0.13, -0.08, 0.),
            vec3(0.018, 0.032, 0.071),
            Quat::from_rotation_z(-0.43),
            DARK,
        );
        for side in [-1., 1.] {
            self.armour(
                p + tilt * vec3(-0.028, -0.009, 0.11 * side),
                vec3(0.087, 0.108, 0.049),
                tilt,
                0.008,
                shell,
            );
            self.plate(
                p + tilt * vec3(-0.025, -0.017, 0.132 * side),
                vec3(0.048, 0.033, 0.009),
                tilt,
                GUNMETAL,
            );
        }
    }

    fn cuirass(&mut self, chest: Vec3, back: Quat, paint: u32, light: u32) {
        self.shell_sections(
            chest,
            back,
            &[
                (-0.441, 0., 0.205, 0.277, DARK),
                (-0.336, 0., 0.273, 0.36, GUNMETAL),
                (-0.255, 0., 0.257, 0.321, DARK),
                (-0.133, 0., 0.247, 0.299, GUNMETAL),
                (-0.104, 0.009, 0.287, 0.33, STEEL),
                (0.053, 0.014, 0.337, 0.411, paint),
                (0.133, 0., 0.26, 0.317, paint),
                (0.154, 0., 0.184, 0.237, GUNMETAL),
                (0.239, 0., 0.151, 0.157, DARK),
            ],
        );
        let crest = chest + back * vec3(0.179, 0.034, 0.);
        self.plate(crest, vec3(0.028, 0.067, 0.152), back, GUNMETAL);
        self.plate(
            crest + back * Vec3::X * 0.015,
            vec3(0.012, 0.029, 0.113),
            back,
            light,
        );
        let pack = chest + back * vec3(-0.176, 0., 0.);
        self.shell_sections(
            pack,
            back,
            &[
                (-0.223, 0., 0.123, 0.224, DARK),
                (-0.19, 0., 0.159, 0.277, GUNMETAL),
                (0.056, 0., 0.162, 0.282, DARK),
                (0.091, 0., 0.168, 0.285, STEEL),
                (0.136, 0., 0.132, 0.258, paint),
            ],
        );
        for side in [-1., 1.] {
            self.plate(
                pack + back * vec3(-0.08, -0.077, 0.063 * side),
                vec3(0.043, 0.186, 0.093),
                back,
                paint,
            );
            let belt = chest + back * vec3(0.069, -0.283, 0.151 * side);
            self.armour(belt, vec3(0.119, 0.126, 0.09), back, 0.01, GUNMETAL);
            self.plate(
                belt + back * vec3(0., 0.033, 0.04 * side),
                vec3(0.089, 0.033, 0.015),
                back,
                STEEL,
            );
        }
    }

    fn sleeve(
        &mut self,
        [shoulder, elbow, hand]: [Vec3; 3],
        side: f32,
        turn: Quat,
        paint: u32,
        trim: u32,
    ) {
        let upper = Quat::from_rotation_arc(Vec3::Y, (shoulder - elbow).normalize());
        self.shell_sections(
            elbow,
            upper,
            &[
                (-0.043, 0., 0.113, 0.111, DARK),
                (0.095, 0., 0.127, 0.126, GUNMETAL),
                (elbow.distance(shoulder), 0., 0.142, 0.145, DARK),
            ],
        );
        let cap = Quat::from_rotation_x(0.398 * side) * Quat::from_rotation_z(0.19);
        self.shell_sections(
            shoulder,
            cap,
            &[
                (-0.121, 0., 0.218, 0.162, GUNMETAL),
                (-0.093, 0., 0.24, 0.176, GUNMETAL),
                (0.049, -0.009, 0.232, 0.184, paint),
                (0.098, -0.012, 0.169, 0.128, paint),
            ],
        );
        self.plate(
            shoulder + cap * vec3(0., 0.097, 0.),
            vec3(0.049, 0.012, 0.129),
            cap,
            trim,
        );
        self.plate(
            shoulder + cap * vec3(0., 0.074, 0.078 * side),
            vec3(0.045, 0.01, 0.057),
            cap * Quat::from_rotation_x(1.052 * side),
            trim,
        );
        self.plate(
            shoulder + cap * vec3(0., -0.005, 0.091 * side),
            vec3(0.041, 0.112, 0.012),
            cap,
            trim,
        );
        let lower = Quat::from_rotation_arc(Vec3::Y, (hand - elbow).normalize());
        let reach = hand.distance(elbow);
        self.shell_sections(
            elbow,
            lower,
            &[
                (-0.04, 0., 0.094, 0.103, DARK),
                (0.046, 0., 0.137, 0.139, DARK),
                (0.069, 0., 0.138, 0.138, STEEL),
                (reach - 0.048, 0., 0.117, 0.115, GUNMETAL),
                (reach, 0., 0.099, 0.092, DARK),
            ],
        );
        self.armour(hand, vec3(0.106, 0.107, 0.11), turn, 0.011, DARK);
    }

    fn boot(&mut self, sole: Vec3, foot: Quat) {
        self.shell_sections(
            sole,
            foot,
            &[
                (0., 0.05, 0.26, 0.133, DARK),
                (0.036, 0.05, 0.26, 0.135, DARK),
                (0.076, 0.042, 0.235, 0.133, GUNMETAL),
                (0.111, 0., 0.139, 0.121, DARK),
                (0.159, 0., 0.137, 0.132, DARK),
            ],
        );
    }

    fn greaves(&mut self, [hip, knee, ankle]: [Vec3; 3], side: f32, paint: u32) {
        let thigh = Quat::from_rotation_arc(Vec3::Y, (hip - knee).normalize());
        self.shell_sections(
            knee,
            thigh,
            &[
                (-0.047, 0., 0.126, 0.128, DARK),
                (0.078, 0., 0.148, 0.138, DARK),
                (0.129, 0., 0.168, 0.151, GUNMETAL),
                (knee.distance(hip), 0., 0.187, 0.169, GUNMETAL),
            ],
        );
        self.armour(
            knee + thigh * vec3(0., 0.209, 0.078 * side),
            vec3(0.119, 0.134, 0.045),
            thigh,
            0.008,
            STEEL,
        );
        let shin = Quat::from_rotation_arc(Vec3::Y, (knee - ankle).normalize());
        self.shell_sections(
            ankle,
            shin,
            &[
                (0., 0., 0.1, 0.104, DARK),
                (0.113, -0.005, 0.121, 0.117, DARK),
                (0.208, -0.012, 0.155, 0.137, GUNMETAL),
                (0.257, -0.006, 0.145, 0.137, STEEL),
                (knee.distance(ankle), 0., 0.125, 0.124, DARK),
            ],
        );
        let pad = Quat::from_rotation_arc(Vec3::Y, (hip - ankle).normalize());
        self.shell_sections(
            knee + pad * vec3(0.057, 0., 0.),
            pad,
            &[
                (-0.087, 0., 0.076, 0.097, STEEL),
                (-0.01, 0.007, 0.099, 0.163, STEEL),
                (0.071, 0., 0.078, 0.148, paint),
            ],
        );
    }

    fn pistol(&mut self, grip: Vec3, aim: Quat, paint: u32) {
        self.plate(
            grip + aim * vec3(0.093, 0.062, 0.),
            vec3(0.249, 0.103, 0.09),
            aim,
            GUNMETAL,
        );
        self.armour(
            grip + aim * vec3(0.079, 0.112, 0.),
            vec3(0.248, 0.053, 0.098),
            aim,
            0.011,
            paint,
        );
        self.plate(
            grip + aim * vec3(0.177, 0.136, 0.),
            vec3(0.031, 0.028, 0.025),
            aim,
            DARK,
        );
        self.plate(
            grip + aim * vec3(0.011, -0.039, 0.),
            vec3(0.066, 0.12, 0.064),
            aim,
            DARK,
        );
        self.shell_sections(
            grip + aim * Vec3::Y * 0.061,
            aim * Quat::from_rotation_z(-FRAC_PI_2),
            &[
                (0.194, 0., 0.08, 0.08, DARK),
                (0.236, 0., 0.08, 0.08, DARK),
                (0.25, 0., 0.068, 0.068, STEEL),
                (0.255, 0., 0.042, 0.042, DARK),
            ],
        );
    }

    fn rifle(&mut self, grip: Vec3, aim: Quat, paint: u32, light: u32) {
        let mut block = |x, y, size, finish| {
            self.plate(grip + aim * vec3(x, y, 0.), size, aim, finish);
        };
        block(-0.119, -0.013, vec3(0.183, 0.062, 0.075), GUNMETAL);
        block(-0.189, -0.036, vec3(0.066, 0.116, 0.081), DARK);
        block(0.069, 0., vec3(0.293, 0.108, 0.099), GUNMETAL);
        block(0.012, -0.068, vec3(0.043, 0.088, 0.056), DARK);
        block(0.091, 0.061, vec3(0.28, 0.021, 0.069), STEEL);
        block(0.021, 0.078, vec3(0.062, 0.049, 0.057), DARK);
        block(0.098, 0.012, vec3(0.089, 0.029, 0.102), DARK);
        block(0.017, 0.012, vec3(0.032, 0.025, 0.104), STEEL);
        self.plate(
            grip + aim * vec3(0.135, -0.092, 0.),
            vec3(0.08, 0.161, 0.062),
            aim * Quat::from_rotation_z(0.192),
            DARK,
        );
        self.shell_sections(
            grip + aim * Vec3::X * 0.192,
            aim * Quat::from_rotation_z(-FRAC_PI_2),
            &[
                (0., 0., 0.093, 0.088, DARK),
                (0.058, 0., 0.103, 0.107, DARK),
                (0.194, 0., 0.093, 0.088, paint),
                (0.229, 0., 0.073, 0.077, STEEL),
            ],
        );
        for (x, y, r, length, metal) in [
            (0.039, 0.112, 0.038, 0.156, DARK),
            (0.118, 0.112, 0.028, 0.011, light),
            (0.509, 0., 0.023, 0.194, STEEL),
            (0.629, 0., 0.036, 0.088, DARK),
            (0.673, 0., 0.023, 0.008, GUNMETAL),
        ] {
            self.add(
                Cylinder::new(r, length).mesh().resolution(8).build(),
                Transform::from_translation(grip + aim * vec3(x, y, 0.))
                    .with_rotation(aim * Quat::from_rotation_z(-FRAC_PI_2)),
                metal,
            );
        }
    }

    pub(super) fn saw(&mut self, grip: Vec3, pitch: f32, paint: u32, light: u32) {
        let turn = Quat::from_rotation_z(pitch);
        let guard = grip + turn * Vec3::X * 0.078;
        self.plate(grip, vec3(0.21, 0.06, 0.057), turn, STEEL);
        self.armour(guard, vec3(0.082, 0.233, 0.115), turn, 0.01, GUNMETAL);
        self.shell_sections(
            guard,
            turn * Quat::from_rotation_z(-FRAC_PI_2),
            &[
                (0., 0., 0.147, 0.099, GUNMETAL),
                (0.613, 0., 0.117, 0.087, GUNMETAL),
                (0.671, 0., 0.063, 0.057, STEEL),
            ],
        );
        self.plate(
            guard + turn * vec3(0.289, 0.073, 0.),
            vec3(0.601, 0.038, 0.091),
            turn * Quat::from_rotation_z(-0.026),
            paint,
        );
        for side in [-1., 1.] {
            self.plate(
                guard + turn * vec3(0.298, 0.011, 0.045 * side),
                vec3(0.523, 0.016, 0.015),
                turn,
                light,
            );
        }
        self.facets(
            (1..=8).flat_map(|n| {
                let point = |x, y, z| guard + turn * vec3(n as f32 * 0.071 + x, y, z);
                let [a, b, c, d, tip] = [
                    point(-0.027, -0.049, 0.031),
                    point(0.027, -0.049, 0.031),
                    point(0.027, -0.049, -0.031),
                    point(-0.027, -0.049, -0.031),
                    point(0.039, -0.113, 0.),
                ];
                [[a, tip, b], [b, tip, c], [c, tip, d], [d, tip, a]]
            }),
            STEEL,
        );
    }

    fn pack(&mut self, chest: Vec3, back: Quat, paint: u32, light: u32) {
        let mount = chest + back * vec3(-0.257, 0.065, 0.);
        self.plate(mount, vec3(0.124, 0.237, 0.476), back, GUNMETAL);
        for side in [-1., 1.] {
            let center = mount + back * vec3(-0.064, 0., side * 0.234);
            let tilt = back * Quat::from_rotation_x(side * 0.186);
            // Continuous casing from the recessed exhaust through the
            // intake lip to the fan hub. The outer collar catches a rim.
            let ring = |y: f32, radius: f32| -> [Vec3; 10] {
                std::array::from_fn(|i| {
                    let (sin, cos) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    center + tilt * vec3(radius * cos, y, -radius * sin)
                })
            };
            let mut from = ring(-0.279, 0.093);
            self.facets((1..9).map(|i| [from[0], from[i + 1], from[i]]), light);
            for (y, radius, color) in [
                (-0.333, 0.101, DARK),
                (-0.316, 0.124, STEEL),
                (-0.209, 0.132, GUNMETAL),
                (-0.171, 0.113, DARK),
                (-0.142, 0.118, light),
                (0.023, 0.147, GUNMETAL),
                (0.217, 0.153, paint),
                (0.258, 0.153, BONE),
                (0.302, 0.151, paint),
                (0.326, 0.144, STEEL),
                (0.326, 0.12, GUNMETAL),
                (0.283, 0.111, DARK),
                (0.283, 0.045, light),
                (0.322, 0.037, GUNMETAL),
            ] {
                let to = ring(y, radius);
                self.ring_band(&from, &to, color);
                from = to;
            }
            self.facets((1..9).map(|i| [from[0], from[i], from[i + 1]]), STEEL);
            let vane = tilt * Quat::from_rotation_z(0.43);
            let fin = center + tilt * vec3(-0.141, 0.181, 0.);
            self.shell_sections(
                fin,
                vane,
                &[
                    (-0.162, 0., 0.136, 0.084, DARK),
                    (0.151, 0., 0.103, 0.048, paint),
                    (0.194, 0., 0.097, 0.042, BONE),
                ],
            );
            self.plate(
                center + tilt * vec3(0., 0.069, side * 0.14),
                vec3(0.085, 0.162, 0.038),
                tilt,
                GUNMETAL,
            );
        }
    }

    pub(super) fn bike(&mut self, paint: u32, light: u32) {
        self.bike_frame(paint, light);
        for mesh in Self::bike_rider(paint, light) {
            self.0.as_mut().unwrap().merge(&mesh).unwrap();
        }
        self.saw(vec3(0.497, 1.152, 0.493), -0.201, paint, light);
    }

    pub(super) fn bike_frame(&mut self, paint: u32, light: u32) {
        for x in [-1.03, 1.03] {
            self.bike_wheel(vec3(x, 0.44, 0.), paint);
        }
        let axis = Quat::from_rotation_z(-FRAC_PI_2);
        // Follow the spine of the frame from the elevated tail, under
        // the saddle, to the steering head. Local X points down.
        self.shell_sections(
            Vec3::ZERO,
            axis,
            &[
                (-1.395, -1.027, 0.083, 0.202, DARK),
                (-1.339, -1.017, 0.117, 0.279, 0xfc523d),
                (-1.144, -1.012, 0.194, 0.423, paint),
                (-0.72, -0.889, 0.296, 0.417, paint),
                (-0.532, -0.757, 0.366, 0.419, GUNMETAL),
                (0.409, -0.818, 0.412, 0.451, GUNMETAL),
                (0.706, -0.964, 0.151, 0.327, STEEL),
            ],
        );
        self.armour(
            vec3(-0.333, 0.899, 0.),
            vec3(0.681, 0.108, 0.392),
            Quat::from_rotation_z(-0.134),
            0.027,
            DARK,
        );
        self.shell_sections(
            Vec3::ZERO,
            axis,
            &[
                (-0.533, -0.532, 0.233, 0.369, DARK),
                (-0.284, -0.515, 0.519, 0.512, GUNMETAL),
                (0.298, -0.558, 0.599, 0.535, DARK),
                (0.513, -0.712, 0.366, 0.419, GUNMETAL),
            ],
        );
        self.shell_sections(
            Vec3::ZERO,
            axis,
            &[
                (-0.152, -0.918, 0.084, 0.276, DARK),
                (0.189, -0.937, 0.294, 0.498, paint),
                (0.418, -0.896, 0.327, 0.55, paint),
                (0.576, -0.904, 0.224, 0.399, DARK),
            ],
        );
        // The screen leans back into the two fork crowns. Narrowing
        // the front of the fairing exposes the wheel in profile.
        let nose = vec3(0.732, 1.125, 0.);
        self.shell_sections(
            nose,
            axis,
            &[
                (-0.241, 0.113, 0.156, 0.339, DARK),
                (-0.09, 0.057, 0.331, 0.576, GUNMETAL),
                (0.082, 0.011, 0.309, 0.628, paint),
                (0.32, 0.047, 0.17, 0.529, paint),
                (0.392, 0.063, 0.135, 0.483, BONE),
                (0.525, 0.093, 0.061, 0.251, paint),
            ],
        );
        self.shell_sections(
            nose,
            axis,
            &[
                (-0.246, -0.245, 0.022, 0.291, GLASS),
                (-0.136, -0.162, 0.122, 0.395, GLASS),
                (0.043, -0.108, 0.188, 0.431, GLASS),
                (0.252, -0.057, 0.045, 0.292, GLASS),
            ],
        );
        self.shell_sections(
            Vec3::ZERO,
            axis,
            &[
                (0.779, -0.824, 0.075, 0.483, GUNMETAL),
                (0.901, -0.911, 0.069, 0.502, GUNMETAL),
                (1.074, -0.932, 0.064, 0.435, paint),
                (1.229, -0.891, 0.05, 0.384, paint),
                (1.362, -0.777, 0.034, 0.263, GUNMETAL),
            ],
        );
        self.panel([0.438, 1.125, 0.], [0.061, 0.066, 0.879], GUNMETAL);
        for s in [-1., 1.] {
            let cheek = vec3(1.093, 1.047, 0.199 * s);
            let yaw = Quat::from_rotation_y(-0.516 * s) * Quat::from_rotation_x(0.289 * s);
            self.armour(cheek, vec3(0.146, 0.1, 0.196), yaw, 0.016, DARK);
            self.plate(
                cheek + yaw * vec3(0.071, 0., 0.),
                vec3(0.017, 0.046, 0.139),
                yaw,
                light,
            );
            self.armour(
                vec3(0.394, 0.821, s * 0.279),
                vec3(0.297, 0.397, 0.144),
                Quat::from_rotation_z(-0.438),
                0.031,
                paint,
            );
            for i in 0..3 {
                self.plate(
                    vec3(0.363 + i as f32 * 0.053, 0.787, s * 0.335),
                    vec3(0.029, 0.135, 0.022),
                    Quat::from_rotation_z(-0.438),
                    GUNMETAL,
                );
            }
            self.bike_suspension(s, paint);
            self.pannier(s, paint);
        }
        let mut legs = Hull::default();
        for s in [-1., 1.] {
            let hip = vec3(-0.291, 0.964, 0.162 * s);
            let knee = vec3(0.117, 0.748, 0.298 * s);
            let ankle = vec3(-0.149, 0.483, 0.303 * s);
            legs.greaves([hip, knee, ankle], s, paint);
            legs.boot(ankle - Vec3::Y * 0.1, Quat::IDENTITY);
            legs.panel([-0.079, 0.361, 0.271 * s], [0.143, 0.048, 0.224], STEEL);
        }
        self.0.as_mut().unwrap().merge(&legs.saddled()).unwrap();
    }

    fn saddled(self) -> Mesh {
        let mut mesh = self.0.unwrap();
        mesh.transform_by(Transform::from_xyz(-0.03, -0.146, 0.).with_scale(Vec3::splat(1.16)));
        mesh
    }

    fn bike_suspension(&mut self, side: f32, paint: u32) {
        let z = side * 0.269;
        self.limb(
            vec3(-1.03, 0.44, z),
            vec3(-0.209, 0.542, z),
            0.123,
            0.086,
            STEEL,
        );
        self.limb(
            vec3(-0.923, 0.451, z),
            vec3(-0.442, 0.778, z),
            0.079,
            0.078,
            GUNMETAL,
        );
        let fork = vec3(1.03, 0.44, z);
        let rake = Quat::from_rotation_z(0.479);
        self.shell_sections(
            fork,
            rake,
            &[
                (-0.065, 0., 0.122, 0.102, GUNMETAL),
                (0.041, 0., 0.141, 0.114, GUNMETAL),
                (0.073, 0., 0.092, 0.089, GUNMETAL),
                (0.354, 0., 0.092, 0.089, STEEL),
                (0.371, 0., 0.139, 0.131, STEEL),
                (0.422, 0., 0.139, 0.131, paint),
                (0.743, 0., 0.128, 0.118, GUNMETAL),
            ],
        );
        self.plate(
            fork + rake * vec3(0.066, 0.267, 0.025 * side),
            vec3(0.069, 0.25, 0.089),
            rake,
            paint,
        );
        for x in [-1.03, 1.03] {
            self.add(
                Cylinder::new(0.068, 0.121).mesh().resolution(8).build(),
                Transform::from_xyz(x, 0.44, side * 0.296)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                DARK,
            );
        }
    }

    fn pannier(&mut self, side: f32, paint: u32) {
        let center = vec3(-0.922, 0.891, side * 0.338);
        let rake = Quat::from_rotation_z(-0.134);
        self.shell_sections(
            center,
            rake,
            &[
                (-0.164, 0.034, 0.451, 0.163, DARK),
                (-0.109, 0., 0.566, 0.231, DARK),
                (0.089, 0., 0.637, 0.237, GUNMETAL),
                (0.113, 0., 0.641, 0.242, STEEL),
                (0.173, 0.009, 0.562, 0.214, paint),
            ],
        );
        self.plate(
            center + rake * vec3(0., 0.173, 0.),
            vec3(0.071, 0.024, 0.19),
            rake,
            DARK,
        );
        let pipe = center + rake * vec3(-0.076, -0.222, 0.);
        self.shell_sections(
            pipe,
            rake * Quat::from_rotation_z(-FRAC_PI_2),
            &[
                (-0.342, 0., 0.128, 0.13, DARK),
                (-0.312, 0., 0.144, 0.151, STEEL),
                (-0.228, 0., 0.176, 0.183, GUNMETAL),
                (0.204, 0., 0.155, 0.151, STEEL),
                (0.589, 0., 0.077, 0.079, GUNMETAL),
            ],
        );
        for x in [-0.133, 0.133] {
            let point = center + rake * vec3(x, -0.018, side * 0.119);
            self.add(
                Cylinder::new(0.086, 0.065).mesh().resolution(8).build(),
                Transform::from_translation(point).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                0xdd4826,
            );
            self.plate(
                point + Vec3::Z * (0.034 * side),
                vec3(0.082, 0.029, 0.014),
                rake,
                BONE,
            );
        }
    }

    // The feet remain on the pegs. Animate the torso, helmet and arms
    // separately so the rider can look through a turn and reach out.
    pub(super) fn bike_rider(paint: u32, light: u32) -> [Mesh; 4] {
        let lean = Quat::from_rotation_z(-0.714);
        let chest = vec3(-0.074, 1.241, 0.);
        let mut jacket = Hull::default();
        jacket.cuirass(chest, lean, paint, light);
        let mut head = Hull::default();
        head.battle_helmet(chest + lean * vec3(0.064, 0.323, 0.), true, paint, true);
        jacket.breastplate(chest + lean * Vec3::Y * 0.072, lean, true, paint);
        let [left, right] = [-1., 1.].map(|s| {
            let mut arm = Hull::default();
            let shoulder = chest + lean * vec3(0., 0.082, 0.221 * s);
            let elbow = vec3(0.139, 1.038, 0.358 * s);
            let hand = vec3(0.401, 1.096, 0.341 * s);
            arm.sleeve([shoulder, elbow, hand], s, Quat::IDENTITY, paint, BONE);
            arm.shoulder_plates(shoulder, s, Harness::Vanguard, true, paint);
            arm.armour(
                hand + vec3(0.076, 0., 0.),
                vec3(0.097, 0.136, 0.185),
                Quat::from_rotation_z(-0.237),
                0.018,
                paint,
            );
            arm.saddled()
        });
        [jacket.saddled(), head.saddled(), left, right]
    }

    fn bike_wheel(&mut self, hub: Vec3, paint: u32) {
        // Both faces are visible. Work outward from the centre of the tread.
        for side in [-1., 1.] {
            let ring = |r: f32, z: f32| -> [Vec3; 16] {
                std::array::from_fn(|i| {
                    let (s, c) = (i as f32 * side * FRAC_PI_2 / 4.).sin_cos();
                    hub + vec3(c * r, s * r, z * side)
                })
            };
            let mut from = ring(0.44, 0.);
            for (r, z, color) in [
                (0.429, 0.112, DARK),
                (0.382, 0.188, DARK),
                (0.317, 0.208, 0x303743),
                (0.293, 0.224, STEEL),
                (0.254, 0.224, paint),
                (0.221, 0.193, DARK),
                (0.143, 0.203, GUNMETAL),
                (0.119, 0.264, STEEL),
            ] {
                let to = ring(r, z);
                self.ring_band(&from, &to, color);
                from = to;
            }
            self.facets((1..15).map(|i| [from[0], from[i], from[i + 1]]), GUNMETAL);
        }
    }
}

#[test]
fn bike_tread_clears_the_road_and_the_forks_at_any_rotation() {
    let tread = bike_tread(LIVERY[0]);
    let points = tread
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(points.iter().all(|&p| {
        let p = Vec3::from(p);
        p.xy().length() <= 0.4401 && p.z.abs() < 0.239
    }));
    for side in [-1., 1.] {
        assert!(points.iter().any(|p| p[2] * side > 0.225));
    }
}

pub(super) fn bike_tread(paint: u32) -> Mesh {
    let mut wheel = Hull::default();
    // The smooth tyre and hub stay on the frame at tactical zoom.
    // Keep these moving parts within the rolling radius and inside the forks.
    for side in [-1., 1.] {
        for i in 0..16 {
            let turn = Quat::from_rotation_z((i as f32 + 0.5) * FRAC_PI_2 / 4.);
            wheel.plate(
                turn * vec3(0., 0.428, 0.062 * side),
                vec3(0.068, 0.014, 0.101),
                turn * Quat::from_rotation_y(-0.362 * side),
                0x303743,
            );
            if i % 4 == 0 {
                wheel.plate(
                    turn * vec3(0., 0.19, 0.21 * side),
                    vec3(0.045, 0.154, 0.026),
                    turn * Quat::from_rotation_z(0.34),
                    STEEL,
                );
                wheel.plate(
                    turn * vec3(-0.019, 0.236, 0.217 * side),
                    vec3(0.037, 0.056, 0.023),
                    turn,
                    paint,
                );
            }
        }
        wheel.panel([0., 0.267, 0.225 * side], [0.047, 0.055, 0.012], BONE);
    }
    wheel.0.unwrap()
}

#[test]
fn the_shared_base_pose_leaves_both_hands_free_for_specialist_kit() {
    let base = body_mesh((LIVERY[0], AZURE), true, false, None, 0.);
    let full = soldier(0, true, false, None, 0.);
    assert!(base.count_vertices() < full.count_vertices());
    assert!(
        base.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .all(|p| p[0] < 0.55)
    );
}

#[test]
fn a_kneeling_gunner_has_both_gloves_on_the_traverse_handles() {
    let mesh = gunner(LIVERY[0], AZURE);
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(points.iter().all(|p| (0.0..1.28).contains(&p[1])));
    for side in [-1., 1.] {
        let grip = vec3(0.585, 0.766, 0.162 * side);
        assert!(points.iter().any(|&v| Vec3::from(v).distance(grip) < 0.093));
    }
}

/// Control handles are centred on (0.585, 0.766, ±0.162).
pub(super) fn gunner(paint: u32, light: u32) -> Mesh {
    let mut hull = Hull::default();
    let pose = Posture::new(0., 0., None, 1., false);
    let vanguard = light == GOLD;
    hull.uniform(&pose, paint, light, None, false, None);
    let anchor = pose.chest + pose.back * Vec3::Y * 0.072;
    hull.battle_helmet(
        anchor + pose.back * vec3(0.041, 0.239, 0.),
        vanguard,
        paint,
        false,
    );
    hull.breastplate(anchor, pose.back, vanguard, paint);
    for side in [-1., 1.] {
        let shoulder = pose.chest + pose.back * vec3(0., 0.072, 0.222 * side);
        hull.shoulder_plates(shoulder, side, Harness::Regular, vanguard, paint);
        let hand = vec3(0.585, 0.766, 0.162 * side);
        let elbow = hinge(shoulder, hand, 0.256, vec3(-0.27, -1., 0.523 * side));
        hull.sleeve([shoulder, elbow, hand], side, Quat::IDENTITY, paint, STEEL);
        hull.plate(hand, vec3(0.043, 0.184, 0.042), Quat::IDENTITY, GUNMETAL);
    }
    hull.0.unwrap()
}
