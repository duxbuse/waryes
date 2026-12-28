//! Poses live only for visible miniatures. The filtered unit position, heading
//! used for commands, and hit-test anchor remain in the simulation frame.
use super::*;
use models::Kind;
use std::f32::consts::{PI, TAU};

pub(super) type Poses = Sightings<Pose>;

impl Poses {
    pub fn update(&mut self, g: &Game, u: &Unit, p: Vec2, dt: f32) -> Pose {
        if g.history.cursor.is_some() {
            return Pose::replay(g, u, p);
        }
        let backing = backing_axis(g, u, p).map(Vec2::to_angle);
        let mut pose = self.previous.remove(&u.id).unwrap_or_else(|| {
            let mut pose = Pose::at(u, p);
            pose.heading = backing.unwrap_or(u.heading);
            pose
        });
        pose.advance_chassis(u, p, dt, backing);
        // Contact damage has no visible shooter event. Animate the observed
        // engagement itself, never a hidden opponent or the rules shot clock.
        pose.engagement = if u.close.engaged {
            pose.engagement + dt
        } else {
            0.
        };
        // Only retain the time of observed launches while the model stays
        // in sight. Hydraulic recovery can outlast the tracer itself.
        for fx in &g.feedback.active {
            if let Some(source) = fx.event.source
                && source.unit.id == u.id
                && source.stage != isle_rules::ShotStage::Landed
                && (0.0..2.).contains(&fx.age)
                && let Some(launch) = pose.launches.get_mut(source.slot)
            {
                *launch = Some((pose.age - fx.age, fx.event.id as usize));
            }
        }
        let mut request = servicing(g, u);
        if catalog().units[u.kind].capacity > 0 {
            let passengers = g
                .state()
                .units
                .iter()
                .filter(|v| v.mounted == Some(u.id))
                .count();
            if request >= 0.96 || pose.passengers.is_some_and(|n| n != passengers) {
                pose.service_hold = 0.65;
            }
            pose.passengers = Some(passengers);
            if pose.service_hold > 0. {
                request = 1.;
                pose.service_hold -= dt;
            }
        }
        pose.service += (request - pose.service) * (1. - (-9. * dt).exp());
        // A short damped roll comes from the visible strike alone. It gives
        // no hint of the shooter's bearing and never moves the pick point.
        pose.impact = g
            .feedback
            .active
            .iter()
            .rev()
            .find_map(|fx| {
                let hit = fx.event.impact?;
                if hit.unit?.id != u.id || !(0.0..0.26).contains(&fx.impact_age()) {
                    return None;
                }
                let kick = match hit.outcome {
                    isle_rules::Outcome::Penetration => 0.085,
                    isle_rules::Outcome::Glance => 0.035,
                    _ => return None,
                };
                let t = fx.impact_age() / 0.26;
                Some(kick * (1. - t).powi(2) * (t * TAU * 1.5).sin())
            })
            .unwrap_or_default();
        if u.hitched() {
            pose.heading = u.heading;
            pose.turret = u.heading;
            pose.recoil = 0.;
        } else if role(u).tank_muzzle().is_some()
            || matches!(
                role(u),
                Kind::Battery | Kind::TrackedAA | Kind::Towed | Kind::FieldGun
            )
        {
            pose.aim(g, u, dt);
        }
        self.current.insert(u.id, pose);
        pose
    }
}

/// A shot is an observed launch. A late hit report must never start a second
/// firing animation or reveal the bearing of an unseen contact.
pub(super) fn action(g: &Game, u: &Unit, slot: usize, heading: f32) -> models::Action {
    let profile = &catalog().units[u.kind];
    let gun = profile.weapons.get(slot);
    let mount = u.weapons.get(slot);
    let shot = g.feedback.active.iter().rev().find(|fx| {
        (0.0..2.).contains(&fx.age)
            && fx.event.source.is_some_and(|s| {
                s.unit.id == u.id && s.slot == slot && s.stage != isle_rules::ShotStage::Landed
            })
    });
    let age = shot.map_or(1000., |fx| fx.age);
    let target = mount.and_then(|w| w.target).and_then(|id| g.unit(id));
    let aim = target
        .map(|v| {
            let p = g.displayed.get(&v.id).copied().unwrap_or(v.pos.into());
            (p, if v.airborne() { role(v).altitude() } else { 0. })
        })
        .or_else(|| {
            let hit = shot?.visual_impact()?;
            let height = hit.unit.filter(|h| h.airborne).map_or(0., |h| {
                models::classify(&catalog().units[h.kind]).altitude()
            });
            Some((hit.pos.into(), height))
        });
    let from = g.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
    let line = aim
        .map(|(p, y)| (p - from, y))
        .filter(|(d, _)| d.length_squared() > 0.01);
    let bearing = mount
        .and_then(|w| w.bearing)
        .or_else(|| line.map(|(d, _)| d.to_angle()));
    let pitch = line.map_or(0., |(d, y)| {
        (y - if u.airborne() { role(u).altitude() } else { 0. }).atan2(d.length())
    });
    let rounds = gun.zip(u.ammo.get(slot));
    let load = if u.team != g.team() {
        1.
    } else if profile.supply_capacity > 0 {
        u.supply_points as f32 / profile.supply_capacity as f32
    } else {
        rounds.map_or(1., |(w, n)| *n as f32 / w.ammo.max(1) as f32)
    };
    let spent = rounds.map_or(0, |(w, n)| w.ammo.saturating_sub(*n));
    let t = (age / 0.26).min(1.);
    models::Action {
        time: if g.history.cursor.is_some() {
            g.history.seconds()
        } else {
            g.state().tick as f32 / HZ as f32
        },
        age,
        aimed: line.is_some() || bearing.is_some(),
        yaw: bearing.map_or(0., |a| gap(heading, a)),
        pitch,
        land: if u.airborne() {
            (u.landing_ticks as f32 / isle_rules::LANDING_TICKS as f32).min(1.)
        } else {
            1.
        },
        kick: (1. - t).powi(2) * (t * 12.).min(1.),
        index: if spent > 0 {
            (spent - 1) as usize
        } else {
            shot.map_or(0, |fx| fx.event.id as usize)
        },
        load: load.clamp(0., 1.),
        ..default()
    }
}

fn servicing(g: &Game, u: &Unit) -> f32 {
    let data = &catalog().units[u.kind];
    let p = Vec2::from(u.pos);
    if data.supply_capacity > 0 {
        return f32::from(
            u.refill_ticks > 0
                || g.state().units.iter().any(|other| {
                    other.team == u.team
                        && other.id != u.id
                        && (other.supply > 0 || other.smoke_service > 0 || other.refill_ticks > 0)
                        && p.distance_squared(other.pos.into()) < data.supply_radius().powi(2)
                }),
        );
    }
    if data.capacity == 0 {
        return 0.;
    }
    match u.orders.first() {
        Some(Command::Unload) => return 1.,
        Some(Command::UnloadAt(at)) => return (1. - p.distance((*at).into()) / 18.).clamp(0., 1.),
        _ => {}
    }
    g.state()
        .units
        .iter()
        .filter(|v| matches!(v.orders.first(), Some(Command::Mount(id)) if *id==u.id))
        .map(|v| ((16. - p.distance(v.pos.into())) / 10.).clamp(0., 1.))
        .fold(0., f32::max)
}

pub(super) fn gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

// Roll one degree per degree/second of yaw, up to a 45° bank.
fn jet_bank(turn_rate: f32) -> f32 {
    turn_rate.clamp(-PI / 4., PI / 4.)
}

/// Travel since this sighting began. Replay stores it at each sample so
/// seeking, reversing and stopping use the same pose as continuous motion.
#[derive(Clone, Copy, Default)]
pub(crate) struct Drive {
    distance: f64,
    turn: f64,
    stride: f32,
    walk_weight: f32,
    feet: [Vec3; 2],
}

impl Drive {
    fn walk(&mut self, delta: Vec2, turn: f32, dt: f32, fraction: f32) {
        let (phase, target) = models::Walker::step(
            &mut self.feet,
            self.stride,
            delta,
            turn,
            self.walk_weight,
            fraction,
        );
        let target = if phase.abs() > 0.01 * dt { target } else { 0. };
        let rate = 6. * dt;
        self.walk_weight += (target - self.walk_weight).clamp(-rate, rate);
        self.stride = (self.stride + phase).rem_euclid(TAU);
    }

    fn advance(&mut self, kind: Kind, travel: f32, turn: f32, dt: f32, delta: Vec2, heading: f32) {
        self.distance += f64::from(travel);
        self.turn += f64::from(turn);
        if kind == Kind::Walker {
            self.walk(Vec2::from_angle(-heading).rotate(delta), turn, dt, 1.);
        } else if kind.squad() {
            // Infantry use a finite set of sampled poses. Limit their cadence.
            let phase = (travel / (4. * models::HALF_STEP * kind.metres()))
                .clamp(-2.45 * dt, 2.45 * dt)
                * TAU;
            self.stride = (self.stride + phase).rem_euclid(TAU);
        }
    }

    pub(crate) fn recorded(
        mut self,
        kind: usize,
        delta: Vec2,
        forward: f32,
        turn: f32,
        dt: f32,
        heading: f32,
    ) -> Self {
        let kind = models::classify(&catalog().units[kind]);
        if kind == Kind::Walker {
            // Replay steps through each recorded arc in two-tick intervals.
            // Interpolate within a transfer so seeks and slow playback agree
            // on where the boot landed, even when the chassis is turning.
            const RATE: f32 = HZ as f32 / 2.;
            let ticks = dt * RATE;
            for tick in 0..ticks.ceil() as usize {
                let step = (ticks - tick as f32).min(1.);
                let facing = heading + turn * ((tick as f32 + 1.) / ticks - 1.);
                self.walk(
                    Vec2::from_angle(-facing).rotate(delta / ticks),
                    turn / ticks,
                    step / RATE,
                    step,
                );
            }
            return self;
        }
        // Recorded infantry face their route, even when the squad's
        // simulation heading is perpendicular to it.
        let travel = if kind.squad() {
            delta.length().copysign(forward)
        } else {
            forward
        };
        self.advance(kind, travel, turn, dt, delta, heading);
        self
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pos: Vec2,
    age: f32,
    heading: f32,
    speed: f32,
    coupling_rate: Option<f32>,
    bank: f32,
    pitch: f32,
    impact: f32,
    drive: Drive,
    crouch: f32,
    rotor: f32,
    turret: f32,
    target: Option<u32>,
    hold: f32,
    recoil: f32,
    service: f32,
    service_hold: f32,
    passengers: Option<usize>,
    launches: [Option<(f32, usize)>; 5],
    engagement: f32,
}

impl Pose {
    // Derive a pose from the recording alone. Seeking cannot inherit a live
    // turret bearing, impulse, or a pose from a previous sighting.
    pub(super) fn replay(g: &Game, u: &Unit, pos: Vec2) -> Self {
        let mut pose = Self::at(u, pos);
        if let Some(axis) = backing_axis(g, u, pos) {
            pose.heading = axis.to_angle();
        }
        let kind = role(u);
        let seconds = g.history.seconds();
        pose.age = seconds;
        pose.service = servicing(g, u);
        pose.engagement = if u.close.engaged { seconds } else { 0. };
        pose.rotor = (seconds * rotor_rate(kind, u)).rem_euclid(TAU);
        if let Some((drive, speed, turn_rate)) = g.history.model_motion(u.id) {
            if kind == Kind::Jet {
                pose.bank = jet_bank(turn_rate) * models::flight(&catalog().units[u.kind]).bank;
            }
            pose.speed = speed;
            pose.drive = drive;
        }
        pose
    }

    pub(super) fn at(u: &Unit, pos: Vec2) -> Self {
        Self {
            pos,
            heading: u.heading,
            turret: u
                .weapons
                .first()
                .and_then(|w| w.bearing)
                .unwrap_or(u.heading),
            ..default()
        }
    }

    pub(super) fn advance(&mut self, u: &Unit, p: Vec2, dt: f32) {
        self.advance_chassis(u, p, dt, None);
    }

    fn advance_chassis(&mut self, u: &Unit, p: Vec2, dt: f32, backing: Option<f32>) {
        if dt <= 0. {
            return;
        }
        let unit = &catalog().units[u.kind];
        let kind = role(u);
        let delta = p - self.pos;
        self.pos = p;
        if position_jump(u, delta) {
            // An unload, reconnect or position correction isn't acceleration.
            *self = Self::at(u, p);
            return;
        }
        self.age += dt;
        let facing_target = u.aim > 0
            && !u.plane()
            && unit
                .weapons
                .iter()
                .zip(&u.weapons)
                .any(|(w, lock)| !w.turret && lock.aim > 0);
        let facing = if kind.squad()
            && !facing_target
            && delta.length_squared() > 0.0001
            && !matches!(u.orders.first(), Some(Command::Reverse(_)))
        {
            delta.to_angle()
        } else {
            u.heading
        };
        let error = gap(self.heading, backing.unwrap_or(facing));
        let turning = if backing.is_some() || self.coupling_rate.is_some() {
            // Ease into the turn, including when Pickup is replaced by a
            // departure order. Limit both yaw rate and angular acceleration.
            let rate = self.coupling_rate.unwrap_or_default();
            let target = (3. * error).clamp(-1.4, 1.4);
            let rate = rate + (target - rate).clamp(-3.5 * dt, 3.5 * dt);
            self.coupling_rate = (backing.is_some() || error.abs() > 0.01).then_some(rate);
            (rate * dt).clamp(-error.abs(), error.abs())
        } else if facing_target {
            error
        } else {
            error * (1. - (-22. * dt).exp())
        };
        self.heading += turning;
        let turn = (turning / dt / 4.).clamp(-1., 1.);
        let dynamics = models::flight(unit);
        let (roll_factor, pitch_factor) = match kind {
            Kind::BastionSiege | Kind::Behemoth => (0.42, 0.61),
            Kind::BastionHunter => (0.69, 0.71),
            Kind::BastionRotary => (0.94, 0.93),
            Kind::Titan | Kind::BastionCommand => (0.76, 0.88),
            Kind::Hunter | Kind::HunterLaser => (1.21, 1.13),
            Kind::HunterCommand | Kind::MissileTank => (1.43, 1.09),
            Kind::Battery => (0.81, 0.73),
            _ => models::ride(unit),
        };
        let bank = match kind {
            Kind::Jet => jet_bank(turning / dt) * dynamics.bank,
            Kind::Lift if u.airborne() => turn * 0.21 * dynamics.bank,
            Kind::Bike => turn * 0.26 * roll_factor,
            Kind::Walker | Kind::JumpSquad | Kind::Squad => 0.,
            _ => turn * 0.038 * roll_factor,
        };
        let response = 1. - (-dynamics.response * dt).exp();
        self.bank += (bank - self.bank) * response;
        let travel = delta.dot(Vec2::from_angle(self.heading));
        let speed = (travel / dt / unit.field_mps().max(1.)).clamp(-1., 1.);
        // A quick weight transfer onto the rear suspension when accelerating,
        // then a softer settle. Reverse motion keeps the hull facing forward.
        let braking = speed.abs() < self.speed.abs() || speed * self.speed < 0.;
        let response = if braking {
            1. - (-26. * dt).exp()
        } else {
            response
        };
        self.pitch += (speed - self.speed) * response * 0.065 * pitch_factor;
        self.pitch *= (-8. * dt).exp();
        self.speed += (speed - self.speed) * response;
        if kind.squad() {
            let cover = if self.speed.abs() < 0.08 {
                ((75. - u.morale) / 50.).clamp(0., 1.)
            } else {
                0.
            };
            self.crouch += (cover - self.crouch) * (1. - (-12. * dt).exp());
        }
        self.drive
            .advance(kind, travel, turning, dt, delta, self.heading);
        self.rotor = (self.rotor + dt * rotor_rate(kind, u)).rem_euclid(TAU);
    }

    fn aim(&mut self, g: &Game, u: &Unit, dt: f32) {
        self.hold = (self.hold - dt).max(0.);
        self.recoil = 0.;
        // Secondary fire never drives the main tube. Never infer an unseen
        // endpoint from the rules' last-shot timestamp or hidden target.
        let firing = g
            .feedback
            .active
            .iter()
            .filter_map(|effect| {
                let shot = effect
                    .event
                    .source
                    .filter(|s| s.stage != isle_rules::ShotStage::Landed)?;
                (effect.age < 0.26 && shot.unit.id == u.id && shot.slot == 0)
                    .then_some((effect, shot))
            })
            .max_by_key(|(effect, _)| effect.event.id);
        if let Some((effect, _)) = firing {
            let t = effect.age / 0.26;
            self.recoil = (1. - t).powi(2) * (t * 12.).min(1.);
        }
        // An observed impact can be older than the current gun orientation.
        if let Some(angle) = u.weapons.first().and_then(|w| w.bearing) {
            self.turret = angle;
            return;
        }
        if catalog().units[u.kind]
            .weapons
            .first()
            .is_some_and(|w| !w.turret)
        {
            self.turret = self.heading;
            return;
        }
        if let Some((effect, shot)) = firing {
            if let Some(strike) = effect.visual_impact() {
                let vector = Vec2::from(strike.pos) - Vec2::from(shot.unit.pos);
                if vector.length_squared() > 0.01 {
                    self.turret = vector.to_angle();
                    self.target = strike.unit.map(|u| u.id);
                    self.hold = 1.2;
                }
            }
            return;
        }
        let explicit = match u.orders.first() {
            Some(Command::Attack(id)) => Some(*id),
            _ => None,
        };
        let target = u
            .weapons
            .first()
            .and_then(|mount| mount.target)
            .or(explicit)
            .or(self.target.filter(|_| self.hold > 0.));
        let aim = target
            .and_then(|id| g.displayed.get(&id))
            .map(|p| *p - self.pos)
            .filter(|v| v.length_squared() > 0.01)
            .map(|v| v.to_angle())
            .unwrap_or_else(|| {
                if self.hold > 0. {
                    return self.turret;
                }
                if matches!(
                    u.orders.first(),
                    Some(
                        Command::AttackGround(_)
                            | Command::SmokeShell(_)
                            | Command::AttackBuilding(_)
                    )
                ) {
                    return self.heading;
                }
                // Slow sector checks only when the primary has no contact.
                let (time, idle) = self.idle(u);
                let sweep = match role(u) {
                    Kind::TrackedAA | Kind::Towed => 0.31,
                    tank if tank.tank_muzzle().is_some() => 0.14,
                    _ => 0.06,
                };
                self.heading + sweep * idle * (1.6 * (time * 0.73).sin()).tanh()
            });
        let error = gap(self.turret, aim);
        let limit = catalog().units[u.kind].turret_rate() * dt;
        self.turret += (error * (1. - (-14. * dt).exp())).clamp(-limit, limit);
    }

    /// Signed metres and accumulated yaw in radians for the two tracks.
    pub(super) fn odometry(&self) -> (f32, f32) {
        (self.drive.distance as f32, self.drive.turn as f32)
    }

    /// Signed velocity and hull direction are already smoothed for the
    /// suspension. The dust follows the same response, including reverse.
    pub(super) fn travel(&self) -> (f32, f32) {
        (self.speed, self.heading)
    }

    // The visual clock belongs to this sighting. A short fade lets motion
    // estimates settle before a newly visible model appears to be parked.
    pub(super) fn idle(&self, u: &Unit) -> (f32, f32) {
        let time = self.age + (u.id % 256) as f32 * 2.4;
        let fade = ((self.age - 0.1) * 2.).clamp(0., 1.);
        (time, fade * (1. - self.speed.abs() * 4.).max(0.))
    }

    fn rest_pose(&self, u: &Unit, body: &mut Transform) {
        let (t, idle) = self.idle(u);
        if idle == 0. {
            return;
        }
        let kind = role(u);
        let (pitch, roll) = match kind {
            Kind::Lift if u.airborne() => {
                let height = 1. - u.landing_ticks as f32 / isle_rules::LANDING_TICKS as f32;
                let hover = models::flight(&catalog().units[u.kind]).hover;
                body.translation.y +=
                    body.scale.y * idle * hover * height * 0.13 * (1.91 * t).sin();
                (
                    hover * 0.018 * (1.61 * t).sin(),
                    hover * 0.024 * (1.37 * t).cos(),
                )
            }
            Kind::Jet => (0.009 * (1.36 * t).sin(), 0.019 * (1.17 * t).cos()),
            _ if kind == Kind::Scout || catalog().units[u.kind].skimmer() => {
                let clearance = if kind == Kind::Scout { 0. } else { 0.1 };
                body.translation.y += body.scale.y * idle * (clearance + 0.09 * (2.56 * t).sin());
                (0.021 * (2.56 * t).cos(), 0.026 * (1.83 * t).sin())
            }
            Kind::Towed | Kind::FieldGun | Kind::Base | Kind::JumpSquad | Kind::Squad => return,
            Kind::Battery if dismounted_gun(u) => return,
            // Low amplitude, two engine frequencies so the suspension beats
            // gently without a whole column rocking in perfect unison.
            _ => (0.003 * (36.7 * t).sin(), 0.004 * (41.2 * t).cos()),
        };
        body.rotation *= Quat::from_rotation_z(pitch * idle) * Quat::from_rotation_x(roll * idle);
    }

    pub(super) fn walker<'a>(
        &self,
        u: &Unit,
        mut root: Transform,
        rig: &'a models::Walker,
    ) -> impl Iterator<Item = (usize, Transform)> + 'a {
        root.rotation *= Quat::from_rotation_y(u.heading - self.heading);
        let (time, idle) = self.idle(u);
        let kick = self.launches[0].map_or(0., |(at, _)| {
            (1. - (self.age - at) / 0.52).clamp(0., 1.).powi(2)
        });
        let (lean, roll) = match catalog().units[u.kind].id.as_str() {
            "sdf_scout_walker" => (-0.122, 0.086),
            "vanguard_exo_armor_kinetic" => (-0.071, 0.065),
            "vanguard_exo_armor_shock" => (-0.153, 0.093),
            "vanguard_iron_walker_assault" => (-0.055, 0.044),
            _ => (-0.043, 0.034),
        };
        let brace = (self.engagement * TAU / 1.5).sin();
        let tilt = Quat::from_rotation_y(0.189 * brace)
            * Quat::from_rotation_z(
                self.pitch
                    + lean * self.speed.abs()
                    + 0.056 * kick
                    + 0.011 * idle * (1.71 * time).cos(),
            )
            * Quat::from_rotation_x(
                self.impact
                    + roll * self.speed * (self.drive.stride + 0.237).sin()
                    + 0.022 * idle * (1.22 * time).sin(),
            );
        let w = self.drive.walk_weight;
        rig.pose(
            root,
            self.drive.stride,
            w * w * (3. - 2. * w),
            tilt,
            self.drive.feet,
        )
    }

    pub(super) fn infantry(
        &self,
        u: &Unit,
        body: Transform,
        rig: &Rig,
        phase: f32,
        watch: f32,
        crouch: f32,
    ) -> (usize, Transform) {
        let mut soldier = *self;
        soldier.drive.stride = (soldier.drive.stride + phase).rem_euclid(TAU);
        if soldier.speed.abs() <= 0.08 && u.aim == 0 {
            soldier.heading += watch;
        }
        soldier.crouch = soldier.crouch.max(crouch.clamp(0., 1.));
        soldier.body(u, body, rig)
    }

    pub fn body(&self, u: &Unit, mut body: Transform, rig: &Rig) -> (usize, Transform) {
        body.rotation *= Quat::from_rotation_y(u.heading - self.heading);
        if let Some(first) = rig.strides {
            if self.speed.abs() > 0.08 {
                return (
                    first + (self.drive.stride / TAU * STEPS as f32) as usize % STEPS,
                    body,
                );
            }
            let step = (self.crouch * CROUCH_STEPS as f32).round() as usize;
            if step > 0
                && let Some(base) = rig.crouches
            {
                return (base + step - 1, body);
            }
        } else {
            body.rotation *= Quat::from_rotation_z(
                self.pitch + models::flight(&catalog().units[u.kind]).tilt * self.speed,
            ) * Quat::from_rotation_x(self.bank + self.impact);
        }
        if !role(u).squad() {
            self.rest_pose(u, &mut body);
        }
        (rig.body, body)
    }

    pub(super) fn station(&self, g: &Game, u: &Unit, slot: usize) -> models::Action {
        let mut state = action(g, u, slot, self.heading);
        if state.age >= 2.
            && let Some(&(time, id)) = self.launches.get(slot).and_then(Option::as_ref)
            && (0.0..2.).contains(&(self.age - time))
        {
            state.age = self.age - time;
            if u.team != g.team() || u.ammo.get(slot).is_none() {
                state.index = id;
            }
        }
        if u.close.engaged
            && catalog().units[u.kind]
                .weapons
                .get(slot)
                .is_some_and(|weapon| {
                    weapon.tags.iter().any(|tag| tag == "melee")
                        || matches!(
                            weapon.id.as_str(),
                            "vanguard_shock_hammer" | "vanguard_walker_fist"
                        )
                })
        {
            state.age = self.engagement.rem_euclid(1.5);
        }
        state.speed = self.speed;
        state.bank = self.bank;
        state.time = self.age;
        state.service = self.service;
        let (distance, turn) = self.odometry();
        state.distance = distance / role(u).metres();
        state.turn = turn;
        state.turret = gap(self.heading, self.turret);
        state.stow = if u.hitched() {
            1.
        } else {
            match u.battery.position {
                isle_rules::Emplacement::Packing(t) => 1. - t as f32 / u.pack_ticks().max(1) as f32,
                isle_rules::Emplacement::SettingUp(t) => t as f32 / u.setup_ticks().max(1) as f32,
                _ => 0.,
            }
            .clamp(0., 1.)
        };
        state
    }

    pub(super) fn fans(&self, kind: Kind) -> impl Iterator<Item = Transform> {
        models::fans(kind, self.rotor)
    }

    pub(super) fn mounted(
        &self,
        g: &Game,
        u: &Unit,
        kind: Kind,
        body: Transform,
    ) -> (Transform, Transform, Vec3) {
        let (mount, barrel, muzzle) = self.attachments(kind, body);
        let Some(tip) = kind.tank_muzzle() else {
            return (mount, barrel, muzzle);
        };
        let a = self.station(g, u, 0);
        let (local, origin) = models::gun_cycle(kind, &a, tip);
        let gun = mount * local;
        (mount, gun, gun.transform_point(origin))
    }

    pub fn attachments(&self, kind: Kind, body: Transform) -> (Transform, Transform, Vec3) {
        let (pivot, yaw) = match kind {
            Kind::Lift => (Vec3::ZERO, self.rotor),
            Kind::Radar => (vec3(-0.4, 0., 0.), self.rotor),
            _ => (Vec3::ZERO, self.turret - self.heading),
        };
        let turn = Quat::from_rotation_y(-yaw);
        let mount = body * Transform::from_translation(pivot - turn * pivot).with_rotation(turn);
        let (axis, tip) = match kind {
            Kind::Towed | Kind::TrackedAA => {
                let y = if kind == Kind::Towed { 0.8 } else { 1.82 };
                (vec3(0.82, 0.56, 0.) * 0.18, vec3(1.45, y + 1.37, 0.))
            }
            Kind::FieldGun => (vec3(0.32, 0.065, 0.), vec3(3.06, 2.01, 0.)),
            Kind::Battery => (Vec3::ZERO, vec3(1.5, 2.75, 0.)),
            _ => (Vec3::X * 0.32, kind.tank_muzzle().unwrap_or_default()),
        };
        let barrel = mount * Transform::from_translation(-axis * self.recoil);
        (mount, barrel, barrel.transform_point(tip))
    }
}

pub(super) fn dismounted_gun(u: &Unit) -> bool {
    // Dismounted guns and stationary uplinks have no engine to idle.
    let gun = &catalog().units[u.kind];
    gun.can_be_transported || gun.road <= 10.
}

fn rotor_rate(kind: Kind, u: &Unit) -> f32 {
    match kind {
        Kind::Lift if u.airborne() => models::flight(&catalog().units[u.kind]).rotor,
        Kind::Lift => 2.,
        Kind::Radar => 1.2,
        Kind::Scout => 7.2,
        _ => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feedback::Effect;
    use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};

    fn tank() -> Unit {
        Unit {
            id: 7,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            hp: 10.,
            ..default()
        }
    }

    fn match_view() -> Game {
        let mut g = Game {
            room: Room::Practice,
            ..default()
        };
        g.view.connected = true;
        g.view.state.phase = Phase::Playing;
        g
    }

    #[test]
    fn jets_bank_into_a_sustained_turn_and_level_out_on_course() {
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_nova_aa")
            .unwrap();
        let dt = 1. / 60.;
        let mut pose = Pose::at(&u, Vec2::ZERO);
        for direction in [-1., 1.] {
            for _ in 0..60 {
                u.heading += direction * PI / 4. * dt;
                pose.advance(&u, pose.pos + Vec2::from_angle(u.heading) * 7., dt);
            }
            assert!((pose.bank - direction * PI / 4.).abs() < 0.02);
            for _ in 0..60 {
                pose.advance(&u, pose.pos + Vec2::from_angle(u.heading) * 7., dt);
            }
            assert!(pose.bank.abs() < 0.01);
        }
    }

    #[test]
    fn suspension_and_snapshot_limits_use_metres_per_second() {
        let u = tank();
        let mut pose = Pose::at(&u, Vec2::ZERO);
        let metres = catalog().units[u.kind].speed / 3.6;
        for step in 1..=60 {
            pose.advance(&u, Vec2::X * (metres * 0.5 * step as f32 / 60.), 1. / 60.);
        }
        assert!((pose.speed - 0.5).abs() < 0.002, "{}", pose.speed);
        assert!(!position_jump(&u, Vec2::X * 20.));
        assert!(position_jump(&u, Vec2::X * 50.));
    }

    #[test]
    fn replay_speed_changes_continue_the_same_step() {
        let mut g = match_view();
        let mut soldier = tank();
        soldier.kind = catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_trooper")
            .unwrap();
        soldier.heading = PI / 2.;
        for (tick, x) in [(0, -8050.), (HZ, -8048.), (2 * HZ, -8047.)] {
            soldier.pos = [x, 0.];
            g.view.state.tick = tick;
            g.view.state.units = vec![soldier.clone()];
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        let sample = |g: &Game| {
            let unit = &g.state().units[0];
            Pose::replay(g, unit, unit.pos.into()).drive.stride
        };
        g.history(0.999);
        let before = sample(&g);
        assert!(gap(0., before).abs() > 0.1, "frozen side step");
        g.history(0.002);
        let after = sample(&g);
        assert!(gap(before, after).abs() < 0.03);
        g.perform(Action::Seek(-10));
        g.history(1.001);
        assert!(gap(sample(&g), after).abs() < 0.001);
    }

    #[test]
    fn walker_keeps_the_stance_foot_planted_between_gait_samples() {
        let u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_scout_walker")
                .unwrap(),
            ..default()
        };
        let mut meshes = Vec::new();
        let rig = models::Walker::new(0, &mut |part| {
            meshes.push(part);
            meshes.len() - 1
        });
        let road = catalog().units[u.kind].road_mps();
        for speed in [7.6, road, -0.5 * road, 4. * road] {
            let mut pose = Pose::at(&u, Vec2::ZERO);
            let mut planted = [None; 2];
            for frame in 0..60 {
                let x = speed * frame.min(45) as f32 / 60.;
                pose.advance(&u, Vec2::X * x, 1. / 60.);
                if frame == 16 {
                    assert_eq!(pose.drive.walk_weight, 1.);
                }
                let root =
                    Transform::from_xyz(x, 0., 0.).with_scale(Vec3::splat(Kind::Walker.metres()));
                let mut toes = [f32::NEG_INFINITY; 2];
                for (part, t) in pose.walker(&u, root, &rig) {
                    let points = meshes[part]
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .unwrap()
                        .as_float3()
                        .unwrap();
                    for &point in points {
                        let p = t.transform_point(point.into());
                        if p.y.abs() < 1e-6 {
                            let toe = &mut toes[usize::from(p.z > 0.)];
                            *toe = toe.max(p.x);
                        }
                    }
                }
                assert!(toes.iter().any(|toe| toe.is_finite()));
                for (contact, toe) in planted.iter_mut().zip(toes) {
                    if toe.is_finite() {
                        let start = *contact.get_or_insert(toe);
                        assert!(
                            (toe - start).abs() < 0.0001,
                            "toe moved from {start} to {toe} at {speed} m/s on frame {frame}"
                        );
                    } else {
                        *contact = None;
                    }
                }
            }
            assert_eq!(pose.drive.walk_weight, 0.);
        }
    }

    fn check_plant(pose: Pose, unit: &Unit, rig: &models::Walker, planted: &mut [Option<Vec3>; 2]) {
        let root = Transform::from_xyz(pose.pos.x, 0., pose.pos.y)
            .with_scale(Vec3::splat(Kind::Walker.metres()))
            .with_rotation(Quat::from_rotation_y(-unit.heading));
        for (i, (_, part)) in pose.walker(unit, root, rig).enumerate() {
            assert!(part.rotation.is_finite() && part.translation.is_finite());
            if i != 1 && i != 6 {
                continue;
            }
            let contact = &mut planted[usize::from(i == 6)];
            if part.translation.y < 1e-6 {
                let toe = part.transform_point(Vec3::X * 0.6);
                let start = *contact.get_or_insert(toe);
                assert!(
                    toe.distance(start) < 0.001,
                    "toe moved {start:?} to {toe:?} at {:?}",
                    pose.pos
                );
            } else {
                *contact = None;
            }
        }
        assert!(planted.iter().any(Option::is_some));
    }

    #[test]
    fn walker_pivots_and_side_steps_without_dragging_the_planted_toe() {
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_scout_walker")
            .unwrap();
        let rig = models::Walker::new(0, &mut |_| 0);
        for (turn, delta) in [
            (0.025, Vec2::ZERO),
            (-0.025, Vec2::ZERO),
            (0., vec2(0., 0.08)),
            (0.012, vec2(0.09, 0.04)),
        ] {
            u.heading = 0.;
            let mut pose = Pose::at(&u, Vec2::ZERO);
            let mut planted = [None; 2];
            for _ in 0..120 {
                pose.impact = 0.085;
                check_plant(pose, &u, &rig, &mut planted);
                u.heading += turn;
                pose.advance(&u, pose.pos + delta, 1. / 60.);
            }
        }

        let mut g = match_view();
        for (tick, heading, z) in [(0, 0., 0.), (HZ, 1.2, 2.)] {
            u.heading = heading;
            u.pos = [-8050., z];
            g.view.state.tick = tick;
            g.view.state.units = vec![u.clone()];
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        let near_toe = |g: &Game| {
            let u = &g.state().units[0];
            let pose = Pose::replay(g, u, u.pos.into());
            let root = Transform::from_xyz(0., 0., u.pos[1])
                .with_scale(Vec3::splat(Kind::Walker.metres()))
                .with_rotation(Quat::from_rotation_y(-u.heading));
            let (_, sole) = pose.walker(u, root, &rig).nth(6).unwrap();
            sole.transform_point(Vec3::X * 0.6)
        };
        let start = near_toe(&g);
        g.history(0.12);
        let during = near_toe(&g);
        assert!(start.distance(during) < 0.001);
        g.perform(Action::Seek(-10));
        g.history(0.12);
        assert_eq!(during, near_toe(&g));
        // Partial frames on both sides of each transfer must use the
        // same world anchor, including after a seek through the turn.
        g.perform(Action::Seek(-10));
        let mut planted = [None; 2];
        for _ in 0..144 {
            g.history(1. / 144.);
            let u = &g.state().units[0];
            let pose = Pose::replay(&g, u, vec2(0., u.pos[1]));
            check_plant(pose, u, &rig, &mut planted);
        }
    }

    #[test]
    fn walker_replants_before_the_ankle_runs_out_of_travel() {
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_scout_walker")
            .unwrap();
        let rig = models::Walker::new(0, &mut |_| 0);
        let road = catalog().units[u.kind].road_mps();
        for (fps, speed) in [(30., road), (60., 10.8), (120., road), (144., road)] {
            // Enter the same corner at many different points in the gait.
            for corner in 20..52 {
                u.heading = 0.;
                let mut pose = Pose::at(&u, Vec2::ZERO);
                let mut planted = [None; 2];
                for frame in 0..corner + 90 {
                    let dt = [0.95, 1.2, 0.9, 0.81, 1.14][frame % 5] / fps;
                    let direction = if frame < corner {
                        Vec2::X
                    } else if frame < corner + 30 {
                        Vec2::Y
                    } else if frame < corner + 55 {
                        -Vec2::Y
                    } else if frame < corner + 70 {
                        Vec2::ZERO
                    } else {
                        -Vec2::X
                    };
                    if direction != Vec2::ZERO {
                        let limit = catalog().units[u.kind].rotation * dt;
                        u.heading += gap(u.heading, direction.to_angle()).clamp(-limit, limit);
                    }
                    pose.advance(&u, pose.pos + direction * speed * dt, dt);
                    pose.impact = 0.085;
                    check_plant(pose, &u, &rig, &mut planted);
                }
            }
        }
    }

    #[test]
    fn walker_replay_preserves_the_step_through_stops_and_reverse() {
        let mut g = match_view();
        let mut walker = tank();
        walker.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_scout_walker")
            .unwrap();
        for (second, x) in [(0, -8050.), (1, -8027.), (2, -8027.), (3, -8038.)] {
            walker.pos = [x, 0.];
            g.view.state.tick = second * HZ;
            g.view.state.units = vec![walker.clone()];
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        let sample = |g: &Game| {
            let u = &g.state().units[0];
            Pose::replay(g, u, u.pos.into()).drive.stride
        };
        g.history(12. / 23.);
        let forward = sample(&g);
        g.history(11. / 23.);
        let at_stop = sample(&g);
        assert_ne!(at_stop, 0.);
        g.history(1.);
        assert_eq!(sample(&g), at_stop);
        g.history(1.);
        assert!(gap(forward, sample(&g)).abs() < 1e-4);
        g.perform(Action::Seek(-2));
        assert_eq!(sample(&g), at_stop);
    }

    #[test]
    fn replay_clock_drives_steps_and_rotors_and_seeking_repeats_the_pose() {
        let mut g = match_view();
        for (n, name) in [
            "sdf_trooper",
            "sdf_scout_walker",
            "sdf_falcon_gunship_at",
            "sdf_horizon",
        ]
        .into_iter()
        .enumerate()
        {
            g.view.state.units.push(Unit {
                id: n as u32 + 1,
                kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
                hp: 10.,
                pos: [-8050., 0.],
                ..default()
            });
        }
        g.history(0.);
        g.view.state.tick += HZ;
        g.view.state.units[0].pos[0] += 2.;
        g.view.state.units[1].pos[0] += 7.;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        let mut poses = Poses::default();
        let mut sample = |g: &Game| {
            let dt = poses.begin(g, 0.03);
            std::array::from_fn::<_, 4, _>(|i| {
                let u = &g.state().units[i];
                let p = poses.update(g, u, u.pos.into(), dt);
                if i < 2 { p.drive.stride } else { p.rotor }
            })
        };
        let start = sample(&g);
        g.history(0.5);
        let mid = sample(&g);
        for (i, (a, b)) in start.into_iter().zip(mid).enumerate() {
            assert_ne!(a, b, "stationary replay part {i}");
        }
        g.perform(Action::Pause);
        g.history(0.75);
        assert_eq!(sample(&g), mid);
        g.perform(Action::Seek(-10));
        assert_eq!(sample(&g), start);
        g.cursor = Some(g.size * 0.5);
        g.perform(Action::Scrub);
        assert_eq!(sample(&g), mid);
    }

    #[test]
    fn soldiers_turn_into_a_side_step_and_take_cover_at_rest_under_suppression() {
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_trooper")
            .unwrap();
        let rig = Rig {
            body: 0,
            mount: None,
            barrel: None,
            strides: Some(1),
            crouches: Some(STEPS + 1),
        };
        let mut pose = Pose::at(&u, Vec2::ZERO);
        let mut p = Vec2::ZERO;
        let dt = 1. / 60.;
        for _ in 0..10 {
            p.y += 0.06;
            pose.advance(&u, p, dt);
        }
        assert!(pose.drive.stride > 0. && pose.heading > 1.2);
        u.morale = 10.;
        for _ in 0..28 {
            pose.advance(&u, p, dt);
        }
        assert!(pose.body(&u, Transform::IDENTITY, &rig).0 > STEPS);
        u.morale = 100.;
        for _ in 0..28 {
            pose.advance(&u, p, dt);
        }
        assert_eq!(pose.body(&u, Transform::IDENTITY, &rig).0, rig.body);
    }

    #[test]
    fn stale_positions_catch_up_immediately_and_ordinary_movement_still_interpolates() {
        let mut g = match_view();
        let mut u = tank();
        u.pos = [-8000., 0.];
        let to = Vec2::from(u.pos);
        let id = u.id;
        g.view.state.units = vec![u];
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(16));
        let mut app = App::new();
        app.insert_resource(g)
            .insert_resource(time)
            .init_resource::<UiScale>()
            .add_systems(Update, refresh);
        app.world_mut().spawn(Window::default());
        let mut sample = |gap| {
            app.world_mut()
                .resource_mut::<Game>()
                .displayed
                .insert(id, to - Vec2::X * gap);
            app.update();
            to.distance(app.world().resource::<Game>().displayed[&id])
        };
        assert!((0.5..0.8).contains(&sample(1.)));
        assert_eq!(sample(500.), 0.);
        assert_eq!(sample(0.01), 0.);
    }

    #[test]
    fn brake_settles_quickly_and_snapshot_corrections_do_not_kick_the_suspension() {
        let u = tank();
        let mut pose = Pose::at(&u, Vec2::ZERO);
        let dt = 1. / 60.;
        for i in 1..=30 {
            pose.advance(&u, Vec2::X * i as f32, dt);
        }
        let stopped = pose.pos;
        for _ in 0..7 {
            pose.advance(&u, stopped, dt);
        }
        assert!(pose.pitch < -0.005);
        assert!(pose.speed.abs() < 0.07, "speed on stop {}", pose.speed);
        pose.advance(&u, Vec2::X * 500., dt);
        assert_eq!(pose.speed, 0.);
        assert_eq!(pose.pitch, 0.);
        assert_eq!(pose.bank, 0.);
    }

    #[test]
    fn a_known_impact_kicks_the_hull_without_indicating_a_hidden_firing_position() {
        let mut g = match_view();
        let u = tank();
        let mut poses = Poses::default();
        let mut next = |g: &Game| {
            let dt = poses.begin(g, 1. / 60.);
            poses.update(g, &u, Vec2::ZERO, dt)
        };
        let level = next(&g);
        g.feedback.active.push(Effect {
            flight: Default::default(),
            age: 0.04,
            event: CombatEvent {
                id: 8,
                tick: 0,
                source: None,
                impact: Some(Impact {
                    pos: u.pos,
                    unit: Some(CombatUnit::from(&u)),
                    outcome: Outcome::Penetration,
                }),
            },
        });
        let hit = next(&g);
        assert_eq!(hit.turret, level.turret);
        assert_eq!(hit.pos, level.pos);
        let rig = Rig {
            body: 0,
            mount: None,
            barrel: None,
            strides: None,
            crouches: None,
        };
        let rotation = |pose: Pose| pose.body(&u, Transform::IDENTITY, &rig).1.rotation;
        assert!(rotation(hit).angle_between(rotation(level)) > 0.02);
        g.feedback.active.clear();
        assert_eq!(rotation(next(&g)), rotation(level));
    }

    #[test]
    fn truck_backs_onto_the_drawbar_without_spinning_at_the_gun() {
        let mut g = match_view();
        let kind = |id: &str| catalog().units.iter().position(|d| d.id == id).unwrap();
        let gun = Unit {
            kind: kind("sdf_light_howitzer"),
            id: 55,
            hp: 5.,
            orders: vec![Command::Mount(54)],
            ..default()
        };
        g.view.state.units = vec![gun];
        let mut truck = Unit {
            kind: kind("sdf_transport_truck"),
            id: 54,
            hp: 5.,
            ..default()
        };
        let mut poses = Poses::default();
        let mut sample = |truck: &Unit, x: f32, dt: f32| {
            poses.begin(&g, dt);
            poses.update(&g, truck, Vec2::X * x, dt)
        };
        sample(&truck, 16., 0.05);
        truck.orders.push(Command::Pickup(55));
        truck.heading = PI;
        for x in [15., 14., 13., 12., 12., 12.] {
            let pose = sample(&truck, x, 0.05);
            assert!(
                pose.heading.abs() < 0.01,
                "the cab turned towards the gun {}",
                pose.heading
            );
            assert!(pose.speed <= 0.);
        }
        truck.orders.clear();
        let after = sample(&truck, 12., 0.05);
        assert!(after.heading.abs() < 0.1);
    }

    #[test]
    fn truck_turns_gradually_during_alignment_and_departure() {
        let truck = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|d| d.id == "sdf_transport_truck")
                .unwrap(),
            heading: PI / 2.,
            ..default()
        };
        for hz in [20, 60, 120] {
            let dt = 1. / hz as f32;
            let mut pose = Pose::at(&truck, Vec2::X * 12.);
            for target in [Some(0.), None] {
                let start = pose.heading;
                for frame in 0..3 * hz {
                    let before = pose.heading;
                    pose.advance_chassis(&truck, pose.pos, dt, target);
                    assert!(gap(before, pose.heading).abs() <= 1.41 * dt);
                    if frame == 0 {
                        assert!(gap(start, pose.heading).abs() <= 3.51 * dt * dt);
                    }
                }
                assert!(gap(pose.heading, target.unwrap_or(truck.heading)).abs() < 0.01);
            }
            assert!(pose.coupling_rate.is_none());
        }
    }

    #[test]
    fn turn_takes_the_short_arc_and_reverse_preserves_orientation() {
        let mut u = tank();
        u.heading = PI - 0.05;
        let mut pose = Pose::at(&u, Vec2::ZERO);
        u.heading = -PI + 0.05;
        pose.advance(&u, Vec2::X, 1. / 60.);
        assert!(pose.heading > PI - 0.05 && pose.heading < PI + 0.05);
        assert!(pose.pitch < 0. && pose.speed < 0.);
        let coarse = pose;
        for _ in 0..12 {
            pose.advance(&u, Vec2::X, 1. / 60.);
        }
        let mut fine = coarse;
        for _ in 0..24 {
            fine.advance(&u, Vec2::X, 1. / 120.);
        }
        assert!(gap(pose.heading, fine.heading).abs() < 0.00001);
        assert!(gap(pose.heading, u.heading).abs() < 0.001);
        assert!(pose.speed.abs() < coarse.speed.abs());
        let (distance, turn) = pose.odometry();
        assert!((distance + 1.).abs() < 0.001);
        assert!((turn - 0.1).abs() < 0.001);
        pose.advance(&u, Vec2::ZERO, 0.);
        assert_eq!(pose.odometry(), (distance, turn));
        pose.advance(&u, Vec2::X * 100., 1. / 60.);
        assert_eq!(pose.odometry(), (0., 0.));
    }

    #[test]
    fn replay_tracks_the_signed_path_and_short_turn_until_contact_breaks() {
        let mut g = match_view();
        let mut u = tank();
        for (second, x, heading) in [
            (0, -8050., PI - 0.1),
            (1, -8040., -PI + 0.1),
            (2, -8040., -PI + 0.1),
            (3, -8040., -PI + 0.7),
            (4, -8940., 0.),
        ] {
            u.pos = [x, 0.];
            u.heading = heading;
            g.view.state.tick = second * HZ;
            g.view.state.units = vec![u.clone()];
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        for (dt, metres, yaw) in [
            (0.5, -5., 0.1),
            (1., -10., 0.2),
            (1., -10., 0.5),
            (1., -10., 0.8),
            (0.5, 0., 0.),
        ] {
            g.history(dt);
            let u = &g.state().units[0];
            let (distance, turn) = Pose::replay(&g, u, u.pos.into()).odometry();
            assert!((distance - metres).abs() < 1e-4);
            assert!((turn - yaw).abs() < 1e-4);
        }
    }

    #[test]
    fn live_and_replay_turrets_follow_the_simulated_bearing() {
        let mut g = match_view();
        let mut gun = tank();
        gun.pos = [-8050., 0.];
        gun.weapons.push(isle_rules::WeaponState {
            bearing: Some(0.4),
            turning: true,
            ..default()
        });
        let mut pose = Pose::at(&gun, gun.pos.into());
        pose.aim(&g, &gun, 0.1);
        assert_eq!(pose.turret, 0.4);
        g.view.state.units = vec![gun];
        g.history(0.);
        g.view.state.tick = HZ;
        g.view.state.units[0].weapons[0].bearing = Some(1.4);
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
        g.history(0.5);
        let u = &g.state().units[0];
        assert!((Pose::replay(&g, u, u.pos.into()).turret - 0.9).abs() < 0.001);
    }

    #[test]
    fn turret_tracks_its_own_visible_contact_before_the_first_shot() {
        let mut g = match_view();
        let mut gun = tank();
        gun.weapons = vec![
            isle_rules::WeaponState {
                target: Some(2),
                ..default()
            },
            isle_rules::WeaponState {
                target: Some(3),
                ..default()
            },
        ];
        let mut pose = Pose::at(&gun, Vec2::ZERO);
        let step = |pose: &mut Pose, g: &Game| {
            pose.advance(&gun, Vec2::ZERO, 0.05);
            pose.aim(g, &gun, 0.05);
        };
        // An unavailable target must have no bearing on the idle sweep.
        let mut sweep = 0_f32;
        for _ in 0..60 {
            step(&mut pose, &g);
            sweep = sweep.max(pose.turret.abs());
        }
        assert!((0.05..0.2).contains(&sweep));
        g.displayed.insert(2, Vec2::Y * 100.);
        g.displayed.insert(3, -Vec2::Y * 80.);
        let before = pose.turret;
        for _ in 0..20 {
            step(&mut pose, &g);
        }
        assert!(((pose.turret - before).to_degrees() - 30.).abs() < 0.001);
        for _ in 0..60 {
            step(&mut pose, &g);
        }
        assert!((pose.turret - PI * 0.5).abs() < 0.001);
        assert_eq!(pose.recoil, 0.);
        g.displayed.remove(&2);
        for _ in 0..80 {
            step(&mut pose, &g);
        }
        assert!(pose.turret.abs() < 0.2);
    }

    #[test]
    fn contact_damage_needs_no_target_or_launch_to_animate_the_hammers() {
        let g = match_view();
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|data| data.id == "vanguard_exo_armor_shock")
            .unwrap();
        u.close.engaged = true;
        let mut poses = Poses::default();
        let pose = poses.update(&g, &u, Vec2::ZERO, 0.136);
        let a = pose.station(&g, &u, 0);
        let arms: Vec<_> = models::outfit(0, &catalog().units[u.kind])
            .details
            .into_iter()
            .filter(|d| d.tip.is_some())
            .collect();
        assert_eq!(arms.len(), 2);
        let swinging = |a: &models::Action| {
            arms.iter()
                .map(|d| (d.motion)(a).rotation.angle_between(Quat::IDENTITY) > 0.2)
                .collect::<Vec<_>>()
        };
        assert_eq!(swinging(&a), [true, false]);
        assert_eq!(
            swinging(&models::Action {
                age: a.age + 0.66,
                ..a
            }),
            [false, true]
        );
        u.close.engaged = false;
        let idle = poses.update(&g, &u, Vec2::ZERO, 0.01);
        assert_eq!(swinging(&idle.station(&g, &u, 0)), [false, false]);
    }

    #[test]
    fn assault_bike_sweeps_its_saw_in_close_combat_without_firing_the_pistol() {
        let g = match_view();
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|data| data.id == "vanguard_spur")
            .unwrap();
        u.close.engaged = true;
        let pose = Poses::default().update(&g, &u, Vec2::ZERO, 0.16);
        let saw = pose.station(&g, &u, 1);
        let pistol = pose.station(&g, &u, 0);
        assert!(saw.age < 0.32 && pistol.age > 1.);
    }

    #[test]
    fn missile_tank_uses_all_eight_canister_mouths() {
        let g = match_view();
        let mut u = tank();
        u.kind = catalog()
            .units
            .iter()
            .position(|data| data.id == "vanguard_missile_tank")
            .unwrap();
        let ammunition = catalog().units[u.kind].weapons[0].ammo;
        let mut points = Vec::new();
        for n in 1..=8 {
            u.ammo = vec![ammunition - n];
            let (_, _, point) =
                Pose::default().mounted(&g, &u, Kind::MissileTank, Transform::IDENTITY);
            assert!((point.x - 1.12).abs() < 0.01 && point.z.abs() > 0.4);
            assert!(!points.contains(&point));
            points.push(point);
        }
    }

    #[test]
    fn tank_flashes_follow_the_barrel_through_traverse_and_recoil() {
        for kind in models::KINDS {
            if kind.tank_muzzle().is_none() {
                continue;
            }
            let gun = models::parts(0, kind, None).barrel.unwrap();
            let vertices = gun
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let front = vertices.iter().map(|p| p[0]).fold(0., f32::max);
            let pose = Pose {
                turret: 1.2,
                recoil: 0.7,
                ..default()
            };
            let body = Transform::from_scale(Vec3::splat(kind.metres()));
            let (_, barrel, flash) = pose.attachments(kind, body);
            let local = barrel.compute_affine().inverse().transform_point3(flash);
            assert!((front - local.x).abs() < 0.001, "{kind:?} muzzle");
        }
    }

    #[test]
    fn recovery_outlasts_the_tracer_but_ends_at_loss_of_sight() {
        let mut g = match_view();
        let u = tank();
        g.feedback.active.push(Effect {
            flight: Default::default(),
            age: 0.253,
            event: CombatEvent {
                id: 14,
                tick: 1,
                source: Some(Launch::new(CombatUnit::from(&u), 0)),
                impact: None,
            },
        });
        let mut poses = Poses::default();
        poses.begin(&g, 0.01);
        poses.update(&g, &u, Vec2::ZERO, 0.01);
        g.feedback.active.clear();
        poses.begin(&g, 0.08);
        let next = poses.update(&g, &u, Vec2::ZERO, 0.08);
        let a = next.station(&g, &u, 0);
        assert!((a.age - 0.333).abs() < 0.001);
        let kick = |k: Kind| {
            let tip = k.tank_muzzle().unwrap();
            tip.x - models::gun_cycle(k, &a, tip).0.transform_point(tip).x
        };
        assert!(kick(Kind::BastionSiege) > kick(Kind::Hunter) + 0.15);
        assert!(next.station(&g, &u, 1).age > 2.);
        poses.begin(&g, 0.08);
        poses.begin(&g, 0.08);
        let back = poses.update(&g, &u, Vec2::ZERO, 0.08);
        assert!(back.station(&g, &u, 0).age > 2.);
    }

    #[test]
    fn shot_moves_the_primary_barrel_only_and_uses_known_endpoints() {
        let mut g = match_view();
        let gun = tank();
        let launch = Launch::new(CombatUnit::from(&gun), 0);
        g.feedback.active.push(Effect {
            flight: Default::default(),
            age: 0.025,
            event: CombatEvent {
                id: 1,
                tick: 1,
                source: Some(launch),
                impact: Some(Impact {
                    pos: [0., 120.],
                    unit: None,
                    outcome: Outcome::StructureHit,
                }),
            },
        });
        let mut pose = Pose::at(&gun, Vec2::ZERO);
        pose.aim(&g, &gun, 0.025);
        let body = Transform::from_xyz(3., 0., 5.);
        let (mount, barrel, tip) = pose.attachments(Kind::Titan, body);
        assert_eq!(mount.translation, body.translation);
        assert!(tip.z > body.translation.z + 2.);
        assert!(barrel.translation.z < body.translation.z - 0.2);
        g.feedback.active[0].age = 0.28;
        pose.aim(&g, &gun, 0.25);
        let (_, returned, rest) = pose.attachments(Kind::Titan, body);
        assert_eq!(returned.translation, body.translation);
        assert!(rest.z > tip.z + 0.2);
        g.feedback.active[0].age = 0.025;
        for source in [None, Some(Launch { slot: 1, ..launch })] {
            g.feedback.active[0].event.source = source;
            let mut idle = Pose::at(&gun, Vec2::ZERO);
            idle.aim(&g, &gun, 0.02);
            assert_eq!((idle.turret, idle.recoil), (0., 0.));
        }
        let mut blind = Pose::at(&gun, Vec2::ZERO);
        g.feedback.active[0].event.source = Some(launch);
        g.feedback.active[0].event.impact = None;
        blind.aim(&g, &gun, 0.025);
        assert_eq!(blind.turret, 0.);
        assert!(blind.recoil > 0.);
    }

    #[test]
    fn paused_poses_freeze_and_old_bearings_cannot_survive_lost_contact_or_a_new_round() {
        let mut poses = Poses::default();
        let mut g = match_view();
        let mut u = tank();
        u.orders.push(Command::Attack(8));
        g.displayed.insert(8, Vec2::Y * 200.);
        let dt = poses.begin(&g, 0.05);
        let first = poses.update(&g, &u, Vec2::ZERO, dt);
        assert!(first.turret > 0.);
        g.paused = true;
        let dt = poses.begin(&g, 0.05);
        assert_eq!(dt, 0.);
        let frozen = poses.update(&g, &u, Vec2::ZERO, dt);
        assert_eq!(first.turret, frozen.turret);
        g.displayed.clear();
        g.paused = false;
        poses.begin(&g, 0.02); // one frame without this unit in sight
        let dt = poses.begin(&g, 0.02);
        assert_eq!(poses.update(&g, &u, Vec2::ZERO, dt).turret, 0.);
        g.view.state.round += 1;
        poses.begin(&g, 0.02);
        assert!(poses.previous.is_empty());
        poses.update(&g, &u, Vec2::ZERO, 0.02);
        g.view.connected = false;
        assert_eq!(poses.begin(&g, 0.02), 0.);
        assert!(poses.previous.is_empty());
        g.view.connected = true;
        g.history.cursor = Some(0);
        assert_eq!(poses.begin(&g, 0.02), 0.);
    }

    #[test]
    fn crowded_frames_reuse_body_and_weapon_storage_and_hide_parts_at_map_zoom() {
        let mut g = match_view();
        g.zoom = g.zoom_for_width(560.);
        g.focus_point([0., 0.]);
        let base = tank();
        g.view.state.units = (1..=40)
            .map(|id| Unit {
                id,
                pos: [(id % 8) as f32 * 18., (id / 8) as f32 * 20.],
                ..base.clone()
            })
            .collect();
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<finish::Surface>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(g)
            .add_systems(Startup, setup)
            .add_systems(Update, animate);
        let count = |world: &mut World| {
            let active = world
                .query::<(&Mesh3d, Option<&Visibility>)>()
                .iter(world)
                .filter(|(_, v)| *v != Some(&Visibility::Hidden))
                .count();
            (world.resource::<Assets<Mesh>>().len(), active)
        };
        app.update();
        let initial = count(app.world_mut());
        // Each Bastion has a hull, turret, barrel, bow gun and paired hydraulic
        // rods. All forty share the marks and the atmospheric contact shadows.
        let tanks = 40 * 5;
        assert_eq!(initial.1, tanks + 2);
        let haze = app.world().resource::<Art>().haze_entity;
        assert_ne!(
            app.world().get::<Visibility>(haze),
            Some(&Visibility::Hidden)
        );
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(count(app.world_mut()), initial);
        app.world_mut().resource_mut::<Game>().settings.quality = settings::Quality::Low;
        app.update();
        assert_eq!(count(app.world_mut()), (initial.0, tanks + 1));
        assert_eq!(
            app.world().get::<Visibility>(haze),
            Some(&Visibility::Hidden)
        );
        let mut game = app.world_mut().resource_mut::<Game>();
        game.settings.quality = settings::Quality::High;
        game.zoom = 1.;
        app.update();
        assert_eq!(count(app.world_mut()), (initial.0, 1));
    }
}
