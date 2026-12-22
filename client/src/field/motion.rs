//! Poses live only for visible miniatures. The filtered unit position, heading
//! used for commands, and hit-test anchor remain in the simulation frame.
use super::*;
use models::Kind;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub(super) struct Poses {
    current: HashMap<u32, Pose>,
    previous: HashMap<u32, Pose>,
    key: Option<(u32, u32)>,
}

impl Poses {
    pub fn begin(&mut self, g: &Game, seconds: f32) -> f32 {
        let state = g.state();
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        let live = g.field_open()
            && g.view.connected
            && g.history.cursor.is_none()
            && state.phase == Phase::Playing;
        if !live
            || self
                .key
                .is_none_or(|(round, tick)| round != state.round || tick > state.tick)
        {
            self.previous.clear();
        }
        self.key = live.then_some((state.round, state.tick));
        if !live || g.solo_paused() {
            0.
        } else {
            seconds.min(0.1)
        }
    }

    pub fn update(&mut self, g: &Game, u: &Unit, p: Vec2, dt: f32) -> Pose {
        if g.history.cursor.is_some() {
            return Pose::replay(g, u, p);
        }
        let mut pose = self
            .previous
            .remove(&u.id)
            .unwrap_or_else(|| Pose::at(u, p));
        pose.advance(u, p, dt);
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
        if matches!(
            role(u),
            Kind::Titan | Kind::Battery | Kind::TrackedAA | Kind::Towed
        ) {
            pose.aim(g, u, dt);
        }
        self.current.insert(u.id, pose);
        pose
    }
}

fn gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pos: Vec2,
    heading: f32,
    speed: f32,
    bank: f32,
    pitch: f32,
    impact: f32,
    stride: f32,
    crouch: f32,
    rotor: f32,
    turret: f32,
    target: Option<u32>,
    hold: f32,
    recoil: f32,
}

impl Pose {
    // Derive a pose from the recording alone. Seeking cannot inherit a live
    // turret bearing, impulse, or a pose from a previous sighting.
    fn replay(g: &Game, u: &Unit, pos: Vec2) -> Self {
        let mut pose = Self::at(u, pos);
        let kind = role(u);
        let seconds = g.history.seconds();
        pose.rotor = (seconds * rotor_rate(kind, u)).rem_euclid(TAU);
        if matches!(kind, Kind::Squad | Kind::Walker)
            && let Some((stride, speed)) = g.history.walk(u.id)
        {
            pose.speed = speed;
            pose.stride = stride;
        }
        pose
    }

    fn at(u: &Unit, pos: Vec2) -> Self {
        Self {
            pos,
            heading: u.heading,
            speed: 0.,
            bank: 0.,
            pitch: 0.,
            impact: 0.,
            stride: 0.,
            crouch: 0.,
            rotor: 0.,
            turret: u.heading,
            target: None,
            hold: 0.,
            recoil: 0.,
        }
    }

    fn advance(&mut self, u: &Unit, p: Vec2, dt: f32) {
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
        let walking = matches!(kind, Kind::Squad | Kind::Walker);
        let facing = if walking
            && delta.length_squared() > 0.0001
            && !matches!(u.orders.first(), Some(Command::Reverse(_)))
        {
            delta.to_angle()
        } else {
            u.heading
        };
        let turning = gap(self.heading, facing) * (1. - (-22. * dt).exp());
        self.heading += turning;
        let turn = (turning / dt / 4.).clamp(-1., 1.);
        let bank = match kind {
            Kind::Jet => 0.46,
            Kind::Lift if u.airborne() => 0.21,
            Kind::Walker | Kind::Squad => 0.,
            _ => 0.038,
        };
        let response = 1. - (-10. * dt).exp();
        self.bank += (turn * bank - self.bank) * response;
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
        self.pitch += (speed - self.speed) * response * 0.065;
        self.pitch *= (-8. * dt).exp();
        self.speed += (speed - self.speed) * response;
        if kind == Kind::Squad {
            let cover = if self.speed.abs() < 0.08 {
                ((u.suppression - 25.) / 50.).clamp(0., 1.)
            } else {
                0.
            };
            self.crouch += (cover - self.crouch) * (1. - (-12. * dt).exp());
        }
        if walking {
            self.stride = (self.stride + dt * cadence(kind, travel / dt) * TAU).rem_euclid(TAU);
        }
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
                let shot = effect.event.source?;
                (effect.age < 0.26 && shot.unit.id == u.id && shot.slot == 0)
                    .then_some((effect, shot))
            })
            .max_by_key(|(effect, _)| effect.event.id);
        if let Some((effect, shot)) = firing {
            let t = effect.age / 0.26;
            self.recoil = (1. - t).powi(2) * (t * 12.).min(1.);
            if let Some(strike) = effect.event.impact {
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
            .unwrap_or(if self.hold > 0. {
                self.turret
            } else {
                self.heading
            });
        let error = gap(self.turret, aim);
        self.turret += (error * (1. - (-14. * dt).exp())).clamp(-4. * dt, 4. * dt);
    }

    /// Signed velocity and hull direction are already smoothed for the
    /// suspension. The dust follows the same response, including reverse.
    pub(super) fn travel(&self) -> (f32, f32) {
        (self.speed, self.heading)
    }

    pub fn body(&self, u: &Unit, mut body: Transform, rig: &Rig) -> (usize, Transform) {
        body.rotation *= Quat::from_rotation_y(u.heading - self.heading);
        if let Some(first) = rig.strides {
            if self.speed.abs() > 0.08 {
                return (
                    first + (self.stride / TAU * STEPS as f32) as usize % STEPS,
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
            body.rotation *=
                Quat::from_rotation_z(self.pitch) * Quat::from_rotation_x(self.bank + self.impact);
        }
        (rig.body, body)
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
            Kind::Battery => (Vec3::ZERO, vec3(1.5, 2.75, 0.)),
            _ => (Vec3::X * 0.32, vec3(2.775, 2.18, 0.)),
        };
        let barrel = mount * Transform::from_translation(-axis * self.recoil);
        (mount, barrel, barrel.transform_point(tip))
    }
}

// Bound cadence in accelerated games independently of travel distance.
fn cadence(kind: Kind, speed: f32) -> f32 {
    if kind == Kind::Walker {
        (speed / 7.6).clamp(-1.25, 1.25)
    } else {
        (speed / 1.34).clamp(-2.45, 2.45)
    }
}

pub(crate) fn replay_stride(kind: usize, heading: f32, velocity: Vec2) -> f32 {
    let kind = models::classify(&catalog().units[kind]);
    if !matches!(kind, Kind::Squad | Kind::Walker) {
        return 0.;
    }
    let speed = velocity
        .length()
        .copysign(velocity.dot(Vec2::from_angle(heading)));
    cadence(kind, speed) * TAU
}

fn rotor_rate(kind: Kind, u: &Unit) -> f32 {
    match kind {
        Kind::Lift if u.airborne() => 14.,
        Kind::Lift => 2.,
        Kind::Radar => 1.2,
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
            Pose::replay(g, unit, unit.pos.into()).stride
        };
        g.history(0.999);
        let before = sample(&g);
        g.history(0.002);
        let after = sample(&g);
        assert!(gap(before, after).abs() < 0.03);
        g.perform(Action::Seek(-10));
        g.history(1.001);
        assert!(gap(sample(&g), after).abs() < 0.001);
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
                if i < 2 { p.stride } else { p.rotor }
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
        assert!(pose.stride > 0. && pose.heading > 1.2);
        u.suppression = 90.;
        for _ in 0..28 {
            pose.advance(&u, p, dt);
        }
        assert!(pose.body(&u, Transform::IDENTITY, &rig).0 > STEPS);
        u.suppression = 0.;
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
        g.displayed.insert(2, Vec2::Y * 100.);
        g.displayed.insert(3, -Vec2::Y * 80.);
        let mut pose = Pose::at(&gun, Vec2::ZERO);
        pose.aim(&g, &gun, 0.05);
        assert!(pose.turret > 0.);
        assert_eq!(pose.recoil, 0.);
        g.displayed.remove(&2);
        pose.aim(&g, &gun, 0.25);
        assert!(pose.turret.abs() < 0.01);
    }

    #[test]
    fn shot_moves_the_primary_barrel_only_and_uses_known_endpoints() {
        let mut g = match_view();
        let gun = tank();
        let launch = Launch {
            unit: CombatUnit::from(&gun),
            slot: 0,
        };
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
        assert_eq!(initial.1, 121); // forty hulls, turrets and barrels plus marks
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(count(app.world_mut()), initial);
        app.world_mut().resource_mut::<Game>().zoom = 1.;
        app.update();
        assert_eq!(count(app.world_mut()), (initial.0, 1));
    }
}
