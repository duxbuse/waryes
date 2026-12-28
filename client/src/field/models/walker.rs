//! One set of rigid meshes per loadout and livery. The field moves only their transforms.
//! Freight and the armoury use the same parts joined in a neutral stance.
use super::*;
use std::f32::consts::TAU;

mod armour;
mod variants;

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
    vanguard: bool,
    legs: [[usize; PIECES]; 2],
}

impl Walker {
    pub fn is_torso(&self, part: usize) -> bool {
        self.torso == part
    }

    pub fn is_foot(&self, part: usize) -> bool {
        self.legs.iter().any(|leg| leg[0] == part)
    }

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

    #[cfg(test)]
    pub fn new(team: usize, store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let (torso, legs) = geometry(LIVERY[team], false);
        Self {
            torso: store(torso),
            vanguard: false,
            legs: legs.map(|leg| leg.map(&mut *store)),
        }
    }

    pub fn fitted(team: usize, u: &UnitType, store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let (torso, legs) = variants::chassis(u, LIVERY[team], [AZURE, EMBER][team]);
        Self {
            torso: store(torso),
            vanguard: u.id.starts_with("vanguard_"),
            legs: legs.map(|leg| leg.map(&mut *store)),
        }
    }

    pub fn showroom(faction: usize, u: &UnitType, store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let (paint, light) = SHOWROOM[faction];
        let (body, legs) = variants::chassis(u, paint, light);
        Self {
            torso: store(equip(body, u, paint, light).assembled()),
            vanguard: u.id.starts_with("vanguard_"),
            legs: legs.map(|leg| leg.map(&mut *store)),
        }
    }

    /// Four times the foot reach advances a full stride. Counting back from
    /// the parking point puts both feet in the showroom stance at the stop.
    pub fn approach(
        &self,
        root: Transform,
        distance: f32,
    ) -> impl Iterator<Item = (usize, Transform)> + '_ {
        let phase = distance * TAU / (4. * REACH);
        let weight = (distance.abs() / REACH).min(1.);
        self.pose(root, phase, weight, Quat::IDENTITY, [Vec3::ZERO; 2])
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
        // Stabilised Vanguard cabs isolate the passenger from the footfall.
        // The same legs still cover the full distance on the same clock.
        let weight_transfer = if self.vanguard { weight * 0.46 } else { weight };
        let mut torso = cab_pose(phase, weight_transfer, tilt);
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

pub(super) fn assembled(paint: u32, _light: u32, stride: Option<f32>) -> Mesh {
    join(geometry(paint, false), stride)
}

fn join((mut body, legs): (Mesh, [[Mesh; PIECES]; 2]), stride: Option<f32>) -> Mesh {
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

fn geometry(paint: u32, vanguard: bool) -> (Mesh, [[Mesh; PIECES]; 2]) {
    let mut body = Hull::default();
    body.walker_torso(paint, vanguard);
    let legs = SIDES.map(|side| {
        let mut foot = Hull::default();
        let ankle = Vec3::Y * ANKLE;
        let knee = ankle + Vec3::Y * LINK;
        foot.shell_sections(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[
                (0., -0.144, 0.699, 0.584, DARK),
                (0.092, -0.144, 0.724, 0.608, DARK),
                (0.154, -0.097, 0.756, 0.634, GUNMETAL),
                (0.317, -0.086, 0.485, 0.506, GUNMETAL),
            ],
        );
        // The load is spread over a heel and two separately shod toes.
        for z in [-0.159, 0.159] {
            foot.shell_sections(
                Vec3::Z * z,
                Quat::IDENTITY,
                &[
                    (0., 0.404, 0.386, 0.261, DARK),
                    (0.106, 0.33, 0.562, 0.286, DARK),
                    (0.207, 0.31, 0.525, 0.274, GUNMETAL),
                ],
            );
            foot.plate(
                vec3(0.338, 0.248, z),
                vec3(0.473, 0.124, 0.241),
                Quat::from_rotation_z(-0.168),
                STEEL,
            );
        }
        foot.pin(ankle, 0.186, 0.581, STEEL);
        foot.pin(ankle + Vec3::Z * (0.295 * side), 0.133, 0.043, DARK);
        foot.pin(ankle + Vec3::Z * (0.321 * side), 0.078, 0.034, paint);
        foot.armour(
            vec3(-0.326, 0.228, 0.),
            vec3(0.279, 0.188, 0.423),
            Quat::from_rotation_z(0.242),
            0.038,
            STEEL,
        );

        let mut shin = Hull::default();
        shin.shell_sections(
            ankle,
            Quat::IDENTITY,
            &[
                (0., 0., 0.283, 0.329, DARK),
                (0.247, -0.033, 0.274, 0.327, GUNMETAL),
                (0.596, -0.016, 0.36, 0.421, GUNMETAL),
                (0.841, 0., 0.343, 0.343, DARK),
            ],
        );
        shin.pin(knee, 0.235, 0.553, paint);
        shin.pin(knee - Vec3::Z * (0.283 * side), 0.143, 0.041, GUNMETAL);
        shin.pin(knee - Vec3::Z * (0.309 * side), 0.068, 0.023, STEEL);
        for (offset, radius, length, metal) in [
            (0.285, 0.193, 0.043, GUNMETAL),
            (0.314, 0.125, 0.047, STEEL),
            (0.342, 0.074, 0.034, DARK),
        ] {
            shin.pin(knee + Vec3::Z * (offset * side), radius, length, metal);
        }
        shin.shell_sections(
            ankle,
            Quat::IDENTITY,
            &[
                (0.199, 0.109, 0.117, 0.319, STEEL),
                (0.295, 0.135, 0.229, 0.405, GUNMETAL),
                (0.536, 0.146, 0.301, 0.451, paint),
                (0.595, 0.142, 0.288, 0.438, BONE),
                (0.69, 0.135, 0.249, 0.417, paint),
            ],
        );
        let shin_face = ankle + vec3(0.302, 0.439, 0.);
        let upright = Quat::from_rotation_z(-FRAC_PI_2);
        shin.armour(shin_face, vec3(0.409, 0.068, 0.409), upright, 0.048, paint);
        shin.insignia(shin_face + Vec3::X * 0.035, upright, 0.315, 0.277, vanguard);
        let mut thigh = Hull::default();
        thigh.shell_sections(
            knee,
            Quat::IDENTITY,
            &[
                (0., 0., 0.271, 0.289, DARK),
                (0.297, 0., 0.327, 0.362, GUNMETAL),
                (0.363, 0., 0.381, 0.423, STEEL),
                (0.713, 0., 0.467, 0.485, GUNMETAL),
                (LINK, 0., 0.337, 0.364, DARK),
            ],
        );
        thigh.armour(
            knee + vec3(-0.019, 0.511, side * 0.211),
            vec3(0.268, 0.31, 0.091),
            Quat::from_rotation_z(-0.131),
            0.023,
            STEEL,
        );
        // The rod slides inside a fixed-length sleeve as the knee folds.
        let mut rod = Hull::default();
        rod.collar(ankle + Vec3::Y * 0.405, 0.067, 0.81, STEEL);
        let mut sleeve = Hull::default();
        sleeve.collar(PIVOT - Vec3::Y * 0.43, 0.111, 0.86, DARK);
        sleeve.collar(PIVOT - Vec3::Y * 0.791, 0.127, 0.089, GUNMETAL);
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

    fn walker_torso(&mut self, paint: u32, vanguard: bool) {
        // A narrow exposed waist keeps the hip pivots and the rotating
        // joint of the cab separate, especially when the near leg is up.
        self.pin(PIVOT, 0.237, 1.923, GUNMETAL);
        self.shell_sections(
            PIVOT,
            Quat::IDENTITY,
            &[
                (-0.189, 0., 0.593, 0.764, DARK),
                (-0.057, 0., 0.912, 1.264, STEEL),
                (0.127, 0., 0.843, 1.293, GUNMETAL),
                (0.2, 0., 0.641, 0.996, DARK),
            ],
        );
        self.collar(vec3(0., 1.997, 0.), 0.502, 0.193, DARK);
        self.collar(vec3(0., 2.042, 0.), 0.521, 0.076, STEEL);
        self.pin(vec3(-0.094, 2.564, 0.), 0.235, 3.092, GUNMETAL);

        for side in SIDES {
            self.pin(PIVOT + Vec3::Z * (side * TRACK), 0.262, 0.499, DARK);
            self.pin(PIVOT + Vec3::Z * (side * 1.079), 0.177, 0.068, STEEL);
            self.pin(PIVOT + Vec3::Z * (side * 1.118), 0.113, 0.062, GUNMETAL);
        }
        if vanguard {
            self.vanguard_cab(paint);
        } else {
            self.scout_cab(paint);
        }
    }

    fn walker_stack(&mut self, side: f32, paint: u32) {
        let stack = vec3(-0.869, 2.7, side * 0.338);
        let lean = Quat::from_rotation_z(0.165);
        self.shell_sections(
            stack,
            lean,
            &[
                (-0.451, 0., 0.457, 0.421, DARK),
                (-0.321, 0., 0.571, 0.511, GUNMETAL),
                (0.173, 0., 0.534, 0.525, GUNMETAL),
                (0.249, 0., 0.511, 0.512, paint),
                (0.333, 0., 0.389, 0.409, STEEL),
            ],
        );
        let ring = |r: f32, y: f32| -> [Vec3; 10] {
            std::array::from_fn(|i| {
                let (s, c) = (i as f32 * TAU / 10.).sin_cos();
                stack + lean * vec3(r * c, y, -r * s)
            })
        };
        let mut from = ring(0.172, 0.317);
        for (r, y, metal) in [
            (0.176, 0.44, DARK),
            (0.201, 0.478, STEEL),
            (0.201, 0.513, STEEL),
            (0.152, 0.513, GUNMETAL),
            (0.146, 0.389, DARK),
        ] {
            let to = ring(r, y);
            self.ring_band(&from, &to, metal);
            from = to;
        }
        self.facets((1..9).map(|i| [from[0], from[i], from[i + 1]]), DARK);
        self.plate(
            stack + lean * vec3(-0.271, -0.044, 0.),
            vec3(0.079, 0.472, 0.327),
            lean,
            DARK,
        );
        for i in -1..=1 {
            self.plate(
                stack + lean * vec3(-0.31, -0.044 + 0.139 * i as f32, 0.),
                vec3(0.108, 0.048, 0.312),
                Quat::from_rotation_z(0.544),
                STEEL,
            );
        }
    }

    fn walker_shoulder(&mut self, side: f32, paint: u32) {
        let shoulder = vec3(-0.094, 2.564, side * 1.168);
        let at = shoulder + Vec3::Y * 0.109;
        self.armour(at, vec3(1.573, 0.701, 0.917), Quat::IDENTITY, 0.121, paint);
        self.armour(
            at + Vec3::Y * 0.368,
            vec3(1.472, 0.114, 0.818),
            Quat::IDENTITY,
            0.093,
            paint,
        );
        self.insignia(at + Vec3::Y * 0.426, Quat::IDENTITY, 1.392, 0.551, false);
        for z in [-0.177, 0.177] {
            self.panel(
                (at + vec3(0.793, 0., z)).into(),
                [0.023, 0.677, 0.168],
                BONE,
            );
        }
        for (offset, radius, length, metal) in [
            (0.315, 0.303, 0.272, GUNMETAL),
            (0.452, 0.236, 0.071, STEEL),
            (0.486, 0.169, 0.048, DARK),
            (0.504, 0.091, 0.053, paint),
        ] {
            self.pin(shoulder + Vec3::Z * (offset * side), radius, length, metal);
        }
        for i in 0..4 {
            let (s, c) = (FRAC_PI_2 * (i as f32 + 0.5)).sin_cos();
            self.pin(
                shoulder + vec3(0.197 * c, 0.197 * s, 0.495 * side),
                0.028,
                0.031,
                DARK,
            );
        }
    }

    fn multilaser(&mut self, side: f32, paint: u32, light: u32) {
        let gun = vec3(0., 2.074, side * 1.341);
        let horizontal = Quat::from_rotation_z(-FRAC_PI_2);
        self.shell_sections(
            gun,
            horizontal,
            &[
                (-0.647, -0.134, 0.288, 0.386, DARK),
                (-0.438, -0.098, 0.454, 0.488, GUNMETAL),
                (0.207, -0.088, 0.495, 0.524, GUNMETAL),
                (0.576, -0.039, 0.442, 0.462, paint),
                (0.682, 0., 0.353, 0.366, DARK),
            ],
        );
        for (x, length, radius, finish) in [
            (0.881, 0.473, 0.133, STEEL),
            (0.762, 0.172, 0.186, GUNMETAL),
            (0.863, 0.063, 0.191, paint),
            (0.973, 0.049, 0.177, STEEL),
            (1.273, 0.411, 0.17, GUNMETAL),
            (1.48, 0.108, 0.141, STEEL),
            (1.54, 0.077, 0.139, DARK),
            (1.581, 0.029, 0.097, light),
        ] {
            self.tube(gun + Vec3::X * x, length, radius, finish);
        }
        for sign in SIDES {
            let turn = if sign > 0. {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_x(HALF)
            };
            self.shell_sections(
                gun,
                turn * horizontal,
                &[
                    (0.954, -0.153, 0.077, 0.167, GUNMETAL),
                    (1.117, -0.169, 0.141, 0.314, GUNMETAL),
                    (1.432, -0.167, 0.133, 0.304, paint),
                    (1.489, -0.162, 0.126, 0.291, BONE),
                    (1.787, -0.149, 0.076, 0.224, paint),
                ],
            );
        }
    }
}

#[test]
fn walker_cab_repeats_the_faction_helmet_profile() {
    for vanguard in [false, true] {
        let (body, _) = geometry(LIVERY[0], vanguard);
        let vertices = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        for side in SIDES {
            let tall = vertices.iter().any(|p| p[1] > 3.62 && p[2] * side > 0.57);
            assert_eq!(tall, vanguard);
        }
    }
}

#[test]
fn walker_guns_project_beyond_the_cab() {
    let body = scout_preview();
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let cab = points
        .iter()
        .filter(|p| p[2].abs() < 0.6)
        .map(|p| p[0])
        .fold(0., f32::max);
    for side in SIDES {
        assert!(points.iter().any(|p| p[2] * side > 1. && p[0] > cab + 0.42));
    }
}

#[test]
fn walker_gun_shrouds_extend_past_the_emitters() {
    let body = scout_preview();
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
    for side in SIDES {
        let mut guard = [0_f32; 2];
        let mut emitter = 0_f32;
        for ([x, y, z], colour) in points.iter().zip(colours) {
            if z * side > 1. && (y - 2.074).abs() < 0.21 {
                if colour[2] > 3. {
                    emitter = emitter.max(*x);
                } else {
                    let half = usize::from(*y > 2.074);
                    guard[half] = guard[half].max(*x);
                }
            }
        }
        assert!(emitter > 1. && guard.into_iter().all(|x| x > emitter));
    }
}

#[test]
fn walker_toe_plates_clear_the_top_of_the_sole() {
    let (_, legs) = geometry(LIVERY[0], false);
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

#[cfg(test)]
fn scout_preview() -> Mesh {
    let mut out = Outfit::new(painted_parts(Kind::Walker, None, LIVERY[0], AZURE));
    scout_arms(&mut out, LIVERY[0], AZURE);
    out.assembled()
}

fn shoulder<const SIDE: i8>(a: &Action) -> Transform {
    let joint = vec3(-0.094, 2.351, SIDE as f32 * 1.341);
    let swing = a.speed * (a.distance * 3.71).sin() * 0.046 * SIDE as f32;
    let yaw = a.yaw.clamp(-0.215, 0.215);
    hinge(
        joint,
        Quat::from_rotation_y(-yaw)
            * Quat::from_rotation_z(a.pitch.clamp(-0.27, 0.34) + swing + 0.021 * a.kick),
    ) * Transform::from_xyz(-a.kick * 0.191, 0., 0.)
}

fn strike<const SIDE: i8>(a: &Action) -> Transform {
    // Alternate the two hammers. The Iron Walker uses just the first beat.
    let delay = if SIDE > 0 { 0.66 } else { 0. };
    let t = ((a.age - delay) / 0.65).clamp(0., 1.);
    // Lift, extend through contact and recover to the low guard.
    let swing = if t < 0.25 {
        (t * TAU).sin() * 0.84
    } else if t < 0.53 {
        0.84 - 1.18 * ((t - 0.25) / 0.28 * FRAC_PI_2).sin().powi(2)
    } else {
        -0.34 * ((1. - t) / 0.47 * FRAC_PI_2).sin().powi(2)
    };
    let reach = ((t - 0.23) / 0.61).clamp(0., 1.);
    let thrust = (reach * HALF).sin().powi(2);
    let step = a.speed * (a.distance * 3.71).sin() * 0.182 * SIDE as f32;
    hinge(
        vec3(-0.094, 2.425, SIDE as f32 * 1.341),
        Quat::from_rotation_y(SIDE as f32 * thrust * 0.21) * Quat::from_rotation_z(swing + step),
    ) * Transform::from_xyz(0.268 * thrust, 0., 0.)
}

fn scout_mount<const SIDE: i8>(a: &Action) -> Transform {
    let side = SIDE as f32;
    let joint = vec3(-0.094, 2.351, side * 1.341);
    let bank = 0.095 * side * a.speed * (3.71 * a.distance).sin();
    let rotation = Quat::from_rotation_y(-a.yaw.clamp(-0.215, 0.215))
        * Quat::from_rotation_z(a.pitch.clamp(-0.27, 0.34) + bank + 0.086 * a.kick);
    hinge(joint, rotation) * Transform::from_xyz(-0.139 * a.kick, 0., 0.)
}

fn scout_arms(out: &mut Outfit, paint: u32, light: u32) {
    for side in SIDES {
        let mut laser = Hull::default();
        laser.multilaser(side, paint, light);
        out.add(
            laser.0.unwrap(),
            0,
            Some(vec3(1.596, 2.074, 1.341 * side)),
            if side < 0. {
                scout_mount::<-1>
            } else {
                scout_mount::<1>
            },
        );
    }
}

fn gauntlet(side: f32, paint: u32, light: u32, hammer: bool) -> Mesh {
    let mut arm = Hull::default();
    let elbow = vec3(-0.215, 1.641, side * 1.341);
    let hand = elbow + vec3(0.879, -0.298, 0.);
    arm.limb(
        elbow,
        elbow + vec3(0.206, 0.845, 0.),
        0.413,
        0.403,
        GUNMETAL,
    );
    arm.pin(elbow, 0.303, 0.514, DARK);
    arm.pin(elbow, 0.186, 0.596, STEEL);
    let upper = elbow + vec3(0.532, 0.165, 0.);
    let attitude = Quat::from_rotation_z(-0.312);
    arm.armour(upper, vec3(0.911, 0.154, 0.541), attitude, 0.064, paint);
    arm.insignia(
        upper + attitude * Vec3::Y * 0.078,
        attitude,
        0.436,
        0.396,
        true,
    );
    arm.limb(elbow, hand, 0.473, 0.52, paint);
    arm.limb(
        elbow + Vec3::Y * 0.29,
        hand + Vec3::Y * 0.29,
        0.088,
        0.196,
        STEEL,
    );
    arm.armour(
        hand,
        vec3(0.613, 0.644, 0.647),
        Quat::IDENTITY,
        0.086,
        GUNMETAL,
    );
    for dy in [-0.196, 0., 0.196] {
        let knuckle = hand + vec3(0.257, dy, 0.);
        arm.armour(
            knuckle,
            vec3(0.289, 0.167, 0.632),
            Quat::IDENTITY,
            0.039,
            paint,
        );
        arm.panel(
            (knuckle + Vec3::X * 0.15).into(),
            [0.02, 0.067, 0.549],
            light,
        );
    }
    if hammer {
        let handle = hand + vec3(0.147, 0., 0.);
        let head = handle + vec3(0.517, 0.927, 0.);
        arm.limb(handle - vec3(0.229, 0.428, 0.), head, 0.131, 0.131, STEEL);
        let turn = Quat::from_rotation_z(-0.508);
        for (x, w, d, tint) in [
            (0., 0.814, 0.529, paint),
            (-0.354, 0.137, 0.662, DARK),
            (0.336, 0.12, 0.684, GUNMETAL),
            (0.423, 0.068, 0.636, light),
            (0.517, 0.134, 0.724, STEEL),
        ] {
            arm.armour(head + turn * Vec3::X * x, vec3(w, d, d), turn, 0.041, tint);
        }
        arm.pin(head, 0.193, 0.586, DARK);
        arm.pin(head, 0.117, 0.61, light);
    }
    arm.0.unwrap()
}

fn rotary<const S: i8>(a: &Action) -> Transform {
    let dir = S as f32;
    shoulder::<1>(a)
        * hinge(
            vec3(0., 2.074 + dir * 0.232, 1.341),
            Quat::from_rotation_x(dir * spool(a.age)),
        )
}

fn iron(out: &mut Outfit, paint: u32, light: u32, fusion: bool) {
    out.add(
        gauntlet(-1., paint, light, false),
        1,
        Some(vec3(1.071, 1.343, -1.341)),
        strike::<-1>,
    );
    let mut pod = Hull::default();
    let hub = vec3(0., 2.074, 1.341);
    pod.armour(hub, vec3(1.412, 0.724, 0.754), Quat::IDENTITY, 0.128, paint);
    pod.tube(hub + Vec3::X * 0.623, 0.469, 0.416, DARK);
    pod.tube(hub + Vec3::X * 0.786, 0.152, 0.437, STEEL);
    pod.pin(hub, 0.264, 0.838, GUNMETAL);
    pod.pin(hub, 0.145, 0.89, BONE);
    pod.gun_hood(hub, 0.472, paint);
    out.add(pod.0.unwrap(), 0, None, shoulder::<1>);
    if fusion {
        for y in [-0.206, 0.206] {
            let mut nozzle = Hull::default();
            let end = hub + vec3(1.723, y, 0.);
            nozzle.tube(end - Vec3::X * 0.53, 1., 0.184, DARK);
            for i in 0..5 {
                let p = end - Vec3::X * (0.276 + i as f32 * 0.126);
                nozzle.tube(p, 0.086, 0.222, STEEL);
                nozzle.tube(p - Vec3::X * 0.064, 0.044, 0.198, light);
            }
            nozzle.muzzle(end, 0.227, GUNMETAL, light);
            out.add(
                nozzle.0.unwrap(),
                0,
                Some(end),
                if y < 0. {
                    variants::nozzle::<0>
                } else {
                    variants::nozzle::<1>
                },
            );
        }
    } else {
        for side in SIDES {
            let mut cluster = Hull::default();
            let centre = hub + Vec3::Y * side * 0.232;
            for i in 0..4 {
                let (s, c) = (i as f32 * FRAC_PI_2).sin_cos();
                let end = centre + vec3(1.979, 0.134 * s, 0.134 * c);
                cluster.tube(end - Vec3::X * 0.676, 1.268, 0.065, STEEL);
                cluster.muzzle(end, 0.078, DARK, 0x090d11);
            }
            for x in [0.981, 1.695] {
                cluster.tube(centre + Vec3::X * x, 0.165, 0.226, GUNMETAL);
                cluster.tube(centre + Vec3::X * (x + 0.094), 0.039, 0.23, paint);
            }
            out.add(
                cluster.0.unwrap(),
                0,
                Some(centre + vec3(1.979, 0., 0.134)),
                if side < 0. { rotary::<-1> } else { rotary::<1> },
            );
        }
    }
}

pub(super) fn refit(u: &UnitType, paint: u32, light: u32) -> Outfit {
    equip(
        join(variants::chassis(u, paint, light), None),
        u,
        paint,
        light,
    )
}

fn equip(body: Mesh, u: &UnitType, paint: u32, light: u32) -> Outfit {
    let mut out = Outfit::new(Parts {
        body,
        barrel: None,
        mount: None,
    });
    variants::hardware(&mut out, u, paint, light);
    match u.id.as_str() {
        "sdf_scout_walker" => scout_arms(&mut out, paint, light),
        "vanguard_iron_walker_assault" | "vanguard_iron_walker_fusion" => {
            iron(&mut out, paint, light, u.id.ends_with("_fusion"))
        }
        _ => {
            // Powered armour has reinforced pauldrons and forearm mounts.
            let mut plates = Hull::default();
            for side in SIDES {
                let at = vec3(0.492, 2.668, side * 1.33);
                plates.armour(
                    at,
                    vec3(0.488, 0.813, 0.943),
                    Quat::from_rotation_z(0.235),
                    0.119,
                    paint,
                );
                for y in [-0.112, 0.112] {
                    plates.plate(
                        at + vec3(0.24 - y * 0.239, y, 0.),
                        vec3(0.038, 0.114, 0.697),
                        Quat::from_rotation_z(0.235),
                        BONE,
                    );
                }
                if u.id.ends_with("_shock") {
                    out.add(
                        gauntlet(side, paint, light, true),
                        0,
                        Some(vec3(1.817, 1.99, 1.341 * side)),
                        if side < 0. { strike::<-1> } else { strike::<1> },
                    );
                    continue;
                }
                let mut pod = Hull::default();
                let at = vec3(0., 2.063, 1.341 * side);
                pod.armour(at, vec3(1.458, 0.795, 0.659), Quat::IDENTITY, 0.122, paint);
                pod.pin(at, 0.291, 0.72, GUNMETAL);
                pod.pin(at, 0.177, 0.75, STEEL);
                pod.pin(at, 0.104, 0.78, light);
                pod.gun_hood(at, 0.376, paint);
                out.add(
                    pod.0.unwrap(),
                    0,
                    None,
                    if side < 0. {
                        shoulder::<-1>
                    } else {
                        shoulder::<1>
                    },
                );
                let count = if side < 0. { 2 } else { 3 };
                for i in 0..count {
                    let mut gun = Hull::default();
                    let tip = at + vec3(1.716, 0.232 * (i as f32 - 0.5 * (count - 1) as f32), 0.);
                    gun.tube(tip - Vec3::X * 0.62, 1.124, 0.083, STEEL);
                    gun.shell_sections(
                        tip,
                        Quat::from_rotation_z(-FRAC_PI_2),
                        &[
                            (-0.69, 0., 0.194, 0.223, STEEL),
                            (-0.469, 0., 0.202, 0.257, paint),
                            (-0.137, 0., 0.182, 0.186, paint),
                        ],
                    );
                    gun.tube(tip - Vec3::X * 0.792, 0.471, 0.111, GUNMETAL);
                    gun.tube(tip - Vec3::X * 0.206, 0.114, 0.106, DARK);
                    gun.muzzle(tip, 0.117, GUNMETAL, 0x090d11);
                    out.add(
                        gun.0.unwrap(),
                        0,
                        Some(tip),
                        variants::rifle_motion(side, i),
                    );
                }
            }
            out.add(plates.0.unwrap(), 0, None, |_| Transform::IDENTITY);
        }
    }
    out
}
