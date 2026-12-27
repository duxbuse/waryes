//! One set of rigid meshes per livery. The field moves only their transforms.
//! Freight and the armoury use the same parts joined in a neutral stance.
use super::*;
use std::f32::consts::TAU;

const HALF: f32 = TAU * 0.5;
const SIDES: [f32; 2] = [-1., 1.];
const LINK: f32 = 0.855;
const PIVOT: Vec3 = Vec3::new(0., 1.78, 0.);
const TRACK: f32 = 0.84;
const ANKLE: f32 = 0.34;
const REACH: f32 = 0.73;
// Change support before the joint stops. The suspension can absorb a
// little extra travel during the first push off after a stop.
const EXTENSION: f32 = 0.79;
const MAX_REACH: f32 = 0.96;
const ROD_LENGTH: f32 = 0.81 + 0.86 - 0.001;
const STANCE_WIDTH: f32 = 0.38;
const SWIVEL: f32 = 0.65;
const BACK: Vec3 = Vec3::new(0.104, 0., 0.);
const PIECES: usize = 5;
// Start in a staggered stance, with the near boot just ahead of the hip.
const NEUTRAL: f32 = TAU * 0.15;

pub(in super::super) struct Walker {
    torso: usize,
    legs: [[usize; PIECES]; 2],
}

impl Walker {
    // Store a horizontal correction and yaw per sole relative to its straight
    // stride. The boot can then stay in place while its hip turns past it.
    pub fn step(
        feet: &mut [Vec3; 2],
        phase: f32,
        delta: Vec2,
        turn: f32,
        weight: f32,
        fraction: f32,
    ) -> (f32, f32) {
        let delta = delta / Kind::Walker.metres();
        let swept = TRACK * turn.abs();
        let distance = delta.length();
        // A side step is shorter to avoid crossing the other leg. Include
        // the distance swept by the hips when turning in place.
        let advance = distance + 2. * (distance - delta.x.abs()).max(0.) + 3. * swept;
        if advance == 0. {
            return (0., 0.);
        }
        let advance = if delta.x < -0.2 * distance {
            -advance
        } else {
            advance
        };
        let phase = phase + NEUTRAL;
        let start = SIDES.map(|side| foot_path(side, phase));
        let prior = [0, 1].map(|i| feet[i] + Vec3::X * (start[i].x * REACH));
        let rotation = Vec2::from_angle(-turn);
        let fixed = [0, 1].map(|i| {
            let hip = Vec2::Y * (SIDES[i] * TRACK);
            let p = rotation.rotate(hip + prior[i].xy()) - delta - hip;
            p.extend(prior[i].z - turn)
        });
        let nominal = advance * TAU / (4. * REACH);
        let step = support_step(phase, nominal, prior, fixed, weight);
        let switch = (remaining(phase, step) / step.abs()).min(1.);
        let stride = Stride {
            delta,
            turn,
            advance,
            step,
            switch,
        };
        for (i, side) in SIDES.into_iter().enumerate() {
            let end = foot_path(side, phase + step);
            // A stopped walker has both boots down, even mid-stride.
            let hold = start[i].y * weight * weight < 1e-5 && end.y < 1e-5;
            let planted = fixed[i];
            let ankle = if hold {
                planted
            } else {
                stride.swing(side, phase, start[i], end, planted)
            };
            let path = if fraction < 1. {
                foot_path(side, phase + step * fraction)
            } else {
                end
            };
            let ankle = if fraction < 1. {
                // Snap sub-millimetre lift at either end to the corresponding contact.
                let contact = if path.y < 0.00015 {
                    if end.y == 0. { ankle } else { planted }
                } else if start[i].y == 0. && end.y > 0. {
                    planted.lerp(
                        ankle,
                        ((fraction - switch) / (1. - switch).max(1e-6)).max(0.),
                    )
                } else {
                    planted.lerp(ankle, (fraction / switch.max(1e-6)).min(1.))
                };
                stride.interpolate(side, fraction, contact)
            } else {
                ankle
            };
            let reach = ankle.xy().clamp_length_max(MAX_REACH);
            feet[i] = vec3(reach.x - path.x * REACH, reach.y, ankle.z);
        }
        // Keep the full-length run high and the shorter pivot steps low.
        let lift = ((distance + swept) / advance.abs()).max(0.4);
        (step * fraction, lift)
    }

    pub fn new(team: usize, store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let (torso, legs) = geometry(LIVERY[team], [AZURE, EMBER][team]);
        Self {
            torso: store(torso),
            legs: legs.map(|leg| leg.map(&mut *store)),
        }
    }

    pub fn pose(
        &self,
        root: Transform,
        phase: f32,
        weight: f32,
        tilt: Quat,
        feet: [Vec3; 2],
    ) -> impl Iterator<Item = (usize, Transform)> + '_ {
        let phase = phase + NEUTRAL;
        // Under impact the cab compresses before the rods can pull apart.
        // The ankles and the floor stay fixed.
        let mut torso = cab_pose(phase, weight, tilt);
        for (side, correction) in SIDES.into_iter().zip(feet) {
            let hip = torso.transform_point(PIVOT + Vec3::Z * (side * TRACK));
            let offset = foot_path(side, phase);
            let height = offset.y * 0.35 * weight;
            let sole = vec2(offset.x * REACH, side * TRACK) + correction.xy();
            let extension = (ROD_LENGTH.powi(2) - sole.distance_squared(hip.xz())).sqrt();
            torso.translation.y -= (hip.y - ANKLE - height - extension).max(0.);
        }
        let legs = SIDES.into_iter().zip(self.legs).zip(feet).flat_map(
            move |((side, leg), correction)| {
                let transforms = leg_pose(side, phase, weight, torso, correction);
                leg.into_iter()
                    .zip(transforms)
                    .map(move |(id, t)| (id, root * t))
            },
        );
        std::iter::once((self.torso, root * torso)).chain(legs)
    }
}

// Angle to the next exchange of support, measured along the current stride.
fn remaining(phase: f32, step: f32) -> f32 {
    let progress = phase.rem_euclid(HALF);
    if step > 0. { HALF - progress } else { progress }
}

fn support_step(phase: f32, nominal: f32, prior: [Vec3; 2], fixed: [Vec3; 2], weight: f32) -> f32 {
    // Never skip an entire swing between two displayed samples.
    let mut step = nominal.clamp(-HALF * 0.96, HALF * 0.96);
    let left = remaining(phase, step);
    let rate = |i: usize| transfer_rate(prior[i], fixed[i]);
    if step.abs() < left {
        let ratio = rate(usize::from(foot_cycle(1., phase) < 0.5));
        // Bring the swinging boot down in time to accept the weight.
        // Spend any remaining travel on the first part of the new step.
        if ratio >= 1. {
            step = (left + step.abs() * (1. - ratio.recip()).max(0.05)).copysign(step);
        } else if left * ratio > step.abs() {
            step = (left * ratio).copysign(step);
        }
    }
    if weight < 0.001 {
        // Select a reachable support on restart and lift the other sole.
        let end = usize::from(foot_cycle(1., phase + step) < 0.5);
        if rate(end) > 1. && rate(1 - end) < rate(end) {
            step -= HALF.copysign(step);
        }
        let progress = (phase + step).rem_euclid(HALF);
        step += progress.clamp(0.025, HALF - 0.025) - progress;
    }
    step
}

struct Stride {
    delta: Vec2,
    turn: f32,
    advance: f32,
    step: f32,
    switch: f32,
}

impl Stride {
    fn swing(&self, side: f32, phase: f32, start: Vec2, end: Vec2, planted: Vec3) -> Vec3 {
        let hip = Vec2::Y * (side * TRACK);
        // Aim for the hip position at mid-stance and blend out the
        // placement error from any change of course during the swing.
        let target = |distance: f32| {
            let t = distance / self.advance;
            let yaw = t * self.turn;
            (self.delta * t + Vec2::from_angle(yaw).rotate(hip) - hip).extend(yaw)
        };
        let mut goal = target(end.x * REACH);
        if end.y > 0. {
            let left = remaining(phase + self.step, self.step) / HALF;
            let before = (left + self.step.abs() / HALF).min(1.);
            let smooth = |x: f32| x * x * (3. - 2. * x);
            let error = planted - target(start.x * REACH - self.advance);
            goal += error * (smooth(left) / smooth(before));
        }
        // A new course can change the target very late in the swing.
        // Limit travel to the airborne part of the tick. Land short
        // rather than snapping sideways.
        let air = if start.y == 0. {
            1. - self.switch
        } else {
            self.switch
        };
        let speed = 4.5 * (self.delta.length() + TRACK * self.turn.abs());
        let next = planted + (goal - planted).clamp_length_max(air * speed);
        let reach = next.xy().clamp_length_max(EXTENSION);
        vec3(
            reach.x,
            reach.y.clamp(-STANCE_WIDTH, STANCE_WIDTH),
            next.z.clamp(-SWIVEL, SWIVEL),
        )
    }

    // Both endpoints are relative to the hip at the end of the tick.
    // Undo only the remaining body motion for a fractional replay sample.
    fn interpolate(&self, side: f32, t: f32, at: Vec3) -> Vec3 {
        let hip = Vec2::Y * (side * TRACK);
        let yaw = self.turn * (1. - t);
        let offset = at.xy() + hip + self.delta * (1. - t);
        (Vec2::from_angle(yaw).rotate(offset) - hip).extend(at.z + yaw)
    }
}

// Fraction of the remaining workspace used by this frame. Extrapolate
// the ankle motion to the first of three stops: the rim, side or swivel.
fn transfer_rate(old: Vec3, fixed: Vec3) -> f32 {
    let step = fixed - old;
    let radial = step.xy().length_squared();
    let dot = old.xy().dot(step.xy());
    let spare = (EXTENSION * EXTENSION - old.xy().length_squared()).max(0.);
    let rim = radial / ((dot * dot + radial * spare).sqrt() - dot).max(1e-6);
    let limit = |value: f32, motion: f32, stop: f32| {
        motion.abs() / (stop - value * motion.signum()).max(1e-6)
    };
    rim.max(limit(old.y, step.y, STANCE_WIDTH))
        .max(limit(old.z, step.z, SWIVEL))
}

// The cab banks over the stance foot and dips at touchdown. Keep both
// soles level, solving the actual hip positions under the cab.
fn cab_pose(phase: f32, weight: f32, tilt: Quat) -> Transform {
    let rotation = tilt * Quat::from_rotation_x(0.023 * phase.sin() * weight);
    let bob = -0.028 * (phase * 2.).cos() * weight;
    // After taking up the small amount of free play, an impact compresses
    // the suspension on the low side. Neither actuator can pull apart.
    let compression = ((tilt * Vec3::Z).y.abs() * TRACK - 0.018).max(0.);
    Transform::from_translation(PIVOT - rotation * PIVOT + Vec3::Y * (bob - compression))
        .with_rotation(rotation)
}

fn foot_cycle(side: f32, phase: f32) -> f32 {
    (phase / TAU + if side < 0. { 0.5 } else { 0. }).rem_euclid(1.)
}

fn foot_path(side: f32, phase: f32) -> Vec2 {
    let cycle = foot_cycle(side, phase);
    if cycle < 0.5 {
        return vec2(1. - 4. * cycle, 0.);
    }
    // Match stance velocity at both ends of the swing. Accelerate over
    // the first fifth and brake over the last, with a flat sole at contact.
    let u = 2. * cycle - 1.;
    let x = if u < 0.2 {
        -1. + u * (12.5 * u - 2.)
    } else if u > 0.8 {
        let t = 1. - u;
        1. - t * (12.5 * t - 2.)
    } else {
        3. * (u - 0.5)
    };
    vec2(x, (4. * u * (1. - u)).powi(2))
}

fn leg_pose(
    side: f32,
    phase: f32,
    weight: f32,
    torso: Transform,
    correction: Vec3,
) -> [Transform; PIECES] {
    // When the vehicle stops, lower the raised foot where it is. Pulling
    // it back to the original stance would drag both soles over the ground.
    let offset = foot_path(side, phase);
    let hip = torso.transform_point(PIVOT + Vec3::Z * (side * TRACK));
    let height = offset.y * 0.35 * weight;
    let sole = vec2(offset.x * REACH, side * TRACK) + correction.xy();
    let foot = vec3(sole.x, height, sole.y);
    let ankle = foot + Vec3::Y * ANKLE;
    // The knee is the forward intersection of two equal circles. Reach
    // the ankle without stretching either link, even as the cab sways.
    let half = (hip - ankle) * 0.5;
    let bend = (LINK * LINK - half.length_squared()).sqrt();
    let knee = ankle + half + half.cross(Vec3::Z).normalize() * bend;
    let align = |origin: Vec3, axis: Vec3| {
        Transform::from_translation(origin)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, axis.normalize()))
    };
    let rod = align(ankle - BACK, half);
    [
        Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(-correction.z)),
        align(ankle, knee - ankle),
        align(knee, hip - knee),
        rod,
        rod.with_translation(hip - BACK),
    ]
}

pub(super) fn assembled(paint: u32, light: u32, stride: Option<f32>) -> Mesh {
    let (mut body, legs) = geometry(paint, light);
    for (side, leg) in SIDES.into_iter().zip(legs) {
        let pose = leg_pose(
            side,
            stride.unwrap_or_default() + NEUTRAL,
            if stride.is_some() { 1. } else { 0. },
            Transform::IDENTITY,
            Vec3::ZERO,
        );
        for (mut part, transform) in leg.into_iter().zip(pose) {
            part.transform_by(transform);
            body.merge(&part).expect("compatible walker meshes");
        }
    }
    body
}

fn geometry(paint: u32, light: u32) -> (Mesh, [[Mesh; PIECES]; 2]) {
    let mut body = Hull::default();
    body.walker_torso(paint, light);
    let legs = SIDES.map(|side| {
        let mut foot = Hull::default();
        foot.armour(
            vec3(0.05, 0.128, 0.),
            vec3(1.21, 0.256, 0.757),
            Quat::IDENTITY,
            0.084,
            DARK,
        );
        for z in [-0.165, 0.165] {
            foot.plate(
                vec3(0.33, 0.264, z),
                vec3(0.51, 0.117, 0.271),
                Quat::from_rotation_z(-0.18),
                STEEL,
            );
        }
        let ankle = Vec3::Y * ANKLE;
        let knee = ankle + Vec3::Y * LINK;
        foot.pin(ankle, 0.194, 0.623, STEEL);
        let mut shin = Hull::default();
        shin.armour(
            (ankle + knee) * 0.5,
            vec3(0.34, 0.82, 0.432),
            Quat::IDENTITY,
            0.037,
            GUNMETAL,
        );
        shin.pin(knee, 0.257, 0.586, paint);
        shin.pin(knee + Vec3::Z * (0.303 * side), 0.14, 0.063, DARK);
        let mut thigh = Hull::default();
        thigh.armour(
            knee + Vec3::Y * (LINK * 0.5),
            vec3(0.409, 0.82, 0.432),
            Quat::IDENTITY,
            0.037,
            STEEL,
        );
        // The rod slides inside a fixed-length sleeve as the knee folds.
        let mut rod = Hull::default();
        rod.limb(ankle, ankle + Vec3::Y * 0.81, 0.104, 0.123, STEEL);
        let mut sleeve = Hull::default();
        sleeve.limb(PIVOT - Vec3::Y * 0.86, PIVOT, 0.193, 0.148, DARK);
        // Bake the same height-dependent finish before moving each origin
        // to its pivot. Surface marks then follow the metal through the cycle.
        let local = |hull: Hull, pivot: Vec3| {
            let mut mesh = hull.0.unwrap();
            mesh.transform_by(Transform::from_translation(-pivot));
            mesh
        };
        [
            foot.0.unwrap(),
            local(shin, ankle),
            local(thigh, knee),
            local(rod, ankle),
            local(sleeve, PIVOT),
        ]
    });
    (body.0.unwrap(), legs)
}

impl Hull {
    fn pin(&mut self, p: Vec3, radius: f32, length: f32, color: u32) {
        self.add(
            Cylinder::new(radius, length).mesh().resolution(8).build(),
            Transform::from_translation(p).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            color,
        );
    }

    fn walker_torso(&mut self, paint: u32, light: u32) {
        for side in SIDES {
            self.pin(PIVOT + Vec3::Z * (side * TRACK), 0.254, 0.566, GUNMETAL);
            self.walker_shoulder(side, paint, light);
        }
        // Both shoulder shells sit on a common axle through the torso.
        self.add(
            Cylinder::new(0.217, 3.311).mesh().resolution(8).build(),
            Transform::from_xyz(-0.094, 2.43, 0.).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            GUNMETAL,
        );
        self.armour(
            vec3(0., 1.83, 0.),
            vec3(1.16, 0.45, 1.56),
            Quat::IDENTITY,
            0.,
            DARK,
        );
        self.armour(
            vec3(-0.08, 2.35, 0.),
            vec3(1.86, 1.16, 1.49),
            Quat::IDENTITY,
            0.103,
            STEEL,
        );
        self.armour(
            vec3(0.365, 2.811, 0.),
            vec3(1.302, 0.701, 1.318),
            Quat::IDENTITY,
            0.121,
            paint,
        );
        self.panel([1., 2.72, 0.], [0.244, 0.392, 0.923], DARK);
        self.panel([1.124, 2.725, 0.], [0.069, 0.139, 0.664], light);
        // Rear heat exchanger behind the raised observation hatch.
        self.panel([-0.606, 2.945, 0.], [0.519, 0.057, 0.921], DARK);
        for i in 0..3 {
            self.panel(
                [-0.769 + 0.164 * i as f32, 2.987, 0.],
                [0.086, 0.049, 0.804],
                GUNMETAL,
            );
        }
        self.collar(vec3(0.294, 3.174, 0.), 0.356, 0.078, GUNMETAL);
        self.collar(vec3(0.294, 3.231, 0.), 0.283, 0.067, STEEL);
        self.panel([0.045, 3.245, 0.], [0.105, 0.106, 0.296], DARK);
        self.panel([0.44, 3.278, 0.], [0.082, 0.059, 0.171], GLASS);
        self.panel([0.795, 3.158, 0.], [0.14, 0.105, 0.479], DARK);
        self.panel([0.874, 3.176, 0.], [0.054, 0.064, 0.39], light);
    }

    fn walker_shoulder(&mut self, side: f32, paint: u32, light: u32) {
        let shoulder = vec3(-0.037, 2.481, side * 1.098);
        let tilt = Quat::from_rotation_x(-side * 0.213);
        self.armour(shoulder, vec3(1.59, 0.722, 0.933), tilt, 0.104, paint);
        // Keep the unit stripe and service cover flush with the sloped shell.
        self.plate(
            shoulder + tilt * vec3(0.322, 0.363, 0.),
            vec3(0.196, 0.041, 0.679),
            tilt,
            BONE,
        );
        self.plate(
            shoulder + tilt * vec3(-0.246, 0.37, 0.),
            vec3(0.631, 0.049, 0.482),
            tilt,
            GUNMETAL,
        );
        self.plate(
            shoulder + tilt * vec3(-0.23, 0.398, 0.),
            vec3(0.506, 0.038, 0.379),
            tilt,
            paint,
        );
        let gun = vec3(0.17, 2.074, side * 1.239);
        self.armour(
            gun,
            vec3(1.374, 0.447, 0.544),
            Quat::IDENTITY,
            0.047,
            GUNMETAL,
        );
        self.tube(gun + Vec3::X * 0.759, 0.342, 0.167, STEEL);
        self.tube(gun + Vec3::X * 0.929, 0.063, 0.11, light);
    }
}

#[test]
fn walker_toe_plates_clear_the_top_of_the_sole() {
    let (_, legs) = geometry(LIVERY[0], AZURE);
    for [foot, ..] in legs {
        let mut plates = 0;
        for face in foot.triangles().unwrap() {
            let [a, b, c] = face.vertices;
            if (b - a).cross(c - a).normalize().y > 0.95
                && face.vertices.iter().any(|v| v.x > 0.4)
                && face.vertices.iter().any(|v| v.y > 0.3)
            {
                plates += 1;
                assert!(face.vertices.iter().all(|v| v.y > 0.256));
            }
        }
        assert!(plates > 0);
    }
}

#[test]
fn walker_keeps_both_links_rigid_through_the_stride() {
    for weight in [0., 0.5, 1.] {
        for roll in [-0.107, 0., 0.107] {
            let tilt = Quat::from_rotation_z(0.055) * Quat::from_rotation_x(roll);
            for frame in 0..=180 {
                let phase = TAU * frame as f32 / 180.;
                let torso = cab_pose(phase, weight, tilt);
                for side in SIDES {
                    let [foot, shin, thigh, rod, sleeve] =
                        leg_pose(side, phase, weight, torso, Vec3::ZERO);
                    let ankle = foot.transform_point(Vec3::Y * ANKLE);
                    let knee = shin.transform_point(Vec3::Y * LINK);
                    let hip = thigh.transform_point(Vec3::Y * LINK);
                    let pin = torso.transform_point(PIVOT + Vec3::Z * (side * TRACK));
                    assert!(shin.translation.abs_diff_eq(ankle, 1e-5));
                    assert!(thigh.translation.abs_diff_eq(knee, 1e-5));
                    assert!(hip.abs_diff_eq(pin, 1e-5));
                    assert!((rod.translation + BACK).abs_diff_eq(ankle, 1e-5));
                    assert!((sleeve.translation + BACK).abs_diff_eq(hip, 1e-5));
                    assert!(rod.translation.distance(sleeve.translation) < 0.81 + 0.86);
                }
            }
        }
    }
}
