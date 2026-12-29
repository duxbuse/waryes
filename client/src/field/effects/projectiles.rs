//! Full paths use two observed contacts. Partial reports carry only the visible model pose.
//! Missiles can overshoot and turn using only the original snapshot.
use super::*;
use crate::feedback::{SMOKE_FADE, TRACER_INTERVAL};

pub(super) const FLAME_DURATION: f32 = 0.25;

#[derive(Clone, Copy)]
struct Trajectory {
    start: Vec3,
    span: Vec3,
    lift: f32,
    departure: Vec3,
    turn: Option<Turn>,
}

#[derive(Clone, Copy)]
struct Turn {
    at: f32,
    approach: [Vec3; 4],
    departure: [Vec3; 4],
}

impl Trajectory {
    fn new(start: Vec3, end: Vec3, flight: Flight, scale: f32) -> Self {
        let span = end - start;
        let distance = span.xz().length();
        let lift = match flight {
            Flight::Shell { kind, .. } => kind.lift(distance),
            Flight::Missile { .. } => (0.065 * distance).min(80. * scale),
            // Horizontal release, then constant downward acceleration.
            Flight::Bomb => (-span.y * 0.25).max(0.),
            _ => 0.,
        };
        Self {
            start,
            span,
            lift,
            departure: Vec3::ZERO,
            turn: None,
        }
    }

    fn flyby(&mut self, flyby: crate::feedback::Flyby, target: Vec3, scale: f32) {
        let forward = vec3(flyby.forward.x, 0., flyby.forward.y) * scale;
        let side = vec3(flyby.side.x, 0., flyby.side.y) * scale;
        let up = Vec3::Y * scale;
        let air = flyby.target.airborne;
        let end = self.start + self.span;
        let pass = target
            + if air {
                side * 19. + up * 3.
            } else {
                side * 10. + up * 1.5
            };
        // Join the two cubic curves at the same velocity. A seeker that
        // loses its aircraft banks around the last sighting, then falls
        // short of completing the turn and dives on the opposite side.
        let desired = if air {
            forward * 64. + up * 8.
        } else {
            forward * 15.
        };
        // Short-range launches must not loop behind the muzzle on approach.
        let ratio = flyby.pass / (1. - flyby.pass);
        let available = (pass - self.start).dot(forward / scale).max(0.);
        let inbound = (desired * ratio).clamp_length_max(available * 0.55);
        let outbound = inbound / ratio;
        let dive = if air {
            target + forward * 62. - side * 47. + up * 6.
        } else {
            end.lerp(pass, 0.35) + up * 1.8
        };
        let climb = self.start.lerp(pass, 0.32) + Vec3::Y * (self.lift * 1.6);
        self.turn = Some(Turn {
            at: flyby.pass,
            approach: [self.start, climb, pass - inbound, pass],
            departure: [pass, pass + outbound, dive, end],
        });
    }

    // Ease a visible round from its cached tube to the simulated arc.
    // Keep the world-space flight and the sight checks on the original
    // trajectory, including when the player changes zoom during launch.
    fn at(self, t: f32) -> Vec3 {
        let u = (t * 4.).clamp(0., 1.);
        self.world(t) + self.departure * ((1. - u).powi(2) * (1. + 2. * u))
    }

    fn world(self, t: f32) -> Vec3 {
        if let Some(turn) = self.turn {
            let ([a, b, c, d], u) = if t < turn.at {
                (turn.approach, t / turn.at)
            } else {
                (turn.departure, (t - turn.at) / (1. - turn.at))
            };
            let v = 1. - u;
            return a * v.powi(3) + b * (3. * v * v * u) + c * (3. * v * u * u) + d * u.powi(3);
        }
        self.start + self.span * t + Vec3::Y * (self.lift * 4. * t * (1. - t))
    }

    fn direction(self, t: f32) -> Vec3 {
        if self.turn.is_some() || self.departure != Vec3::ZERO {
            return (self.at(t + 0.001) - self.at(t - 0.001)).normalize_or_zero();
        }
        (self.span + Vec3::Y * (self.lift * (4. - 8. * t))).normalize_or_zero()
    }

    fn wisps(
        self,
        kind: Sound,
        pixel: f32,
        progress: f32,
        seed: f32,
        since_impact: f32,
        mut emit: impl FnMut(Vec3, f32, f32),
    ) {
        let (count, width, opacity, lifetime) = match kind {
            Sound::Missile | Sound::Launcher => (32, 12., 0.82, SMOKE_FADE),
            Sound::Artillery => (20, 6., 0.43, 0.27),
            Sound::Mortar => (16, 4.5, 0.34, 0.22),
            Sound::Cannon => (12, 4., 0.22, 0.10),
            _ => return,
        };
        let radius = pixel * width;
        // The long approach can be much faster than the final turn. Give
        // each curve its own fixed emission spacing, joined at the pass.
        let spacing = |distance: f32| (radius / distance).min(1. / count as f32);
        let (split, before, after) = if let Some(turn) = self.turn {
            let speed =
                |p: [Vec3; 4]| p.windows(2).map(|s| s[0].distance(s[1])).fold(0., f32::max) * 3.;
            (
                turn.at,
                spacing(speed(turn.approach) / turn.at),
                spacing(speed(turn.departure) / (1. - turn.at)),
            )
        } else {
            let step = spacing(self.span.length() + 2. * self.lift);
            (0., step, step)
        };
        let cooling = since_impact.max(0.) / lifetime;
        // Sample fixed points along the arc. Each wisp lingers where it
        // formed, even if the next frame skips several emission points.
        let head = (progress - split) / if progress < split { before } else { after };
        for i in 0..count {
            let index = head.floor() - i as f32;
            let u = split + index * if index < 0. { before } else { after };
            let age = (head - index) / count as f32 + cooling;
            if u < 0. || age >= 1. {
                break;
            }
            let drift = (u * 67. + seed * 23.).sin() * age;
            let wisp = self.at(u) + radius * (Vec3::X * drift + Vec3::Y * age * age * 2.);
            emit(
                wisp,
                radius * (1. + age * 1.5 + 0.15 * (u * 63.).cos()),
                opacity * (1. - age).powi(2),
            );
        }
    }
}

impl Painter<'_> {
    // A flared throat and a tapered jet share one axis with the bore. A
    // muzzle brake also vents propellant to either side of the barrel.
    pub(super) fn discharge(
        &mut self,
        shot: &Shot,
        muzzle: Vec3,
        end: Vec3,
        radius: f32,
        fade: f32,
        air: &mut atmosphere::Air,
    ) {
        let span = end - muzzle;
        let axis = span.normalize_or_zero();
        let rise = match shot.flight {
            Flight::Shell { kind, .. } => kind.lift(axis.xz().length()) * 4.,
            _ => 0.,
        };
        let bore = (axis + Vec3::Y * rise).normalize_or(Vec3::X);
        let side = bore.cross(Vec3::Y).normalize_or(Vec3::X);
        let energy = matches!(shot.kind, Sound::Energy | Sound::Lance);
        let brake = matches!(shot.kind, Sound::Cannon | Sound::Artillery);
        let width = radius * fade * if energy { 0.28 } else { 0.51 };
        let reach = (radius * fade * if energy { 1.5 } else { 2.4 }).min(span.length() * 0.4);
        let tint = shot.tint();
        let mut jet = |axis: Vec3, right: Vec3, width: f32, reach: f32| {
            let up = right.cross(axis);
            let ring = std::array::from_fn::<_, 7, _>(|i| {
                let a = (shot.seed + i as f32 / 7.) * std::f32::consts::TAU;
                let (s, c) = a.sin_cos();
                let ripple = (a * 3. + shot.age * 61.).sin();
                muzzle
                    + axis * reach * (0.28 + ripple * 0.05)
                    + (up * s + right * c) * width * (1. + ripple * 0.24)
            });
            let lip = ring.map(|p| {
                let depth = (p - muzzle).dot(axis);
                let flare = (depth / reach.max(self.pixel * 0.01) - 0.28) * 4.;
                p + axis * reach * (0.32 + flare) - (p - muzzle - axis * depth) * 0.38
            });
            let nose = muzzle + axis * reach;
            for i in 0..7 {
                let a = ring[i];
                let j = (i + 1) % 7;
                let b = ring[j];
                let heat = 0.5 + 0.38 * (i as f32 * 2.4 + shot.seed).sin();
                self.ink
                    .tri(muzzle, a, b, self.glow(tint.lerp(WHITE, heat)));
                self.ink
                    .quad(a, lip[i], lip[j], b, self.glow(tint * (0.3 + 0.42 * heat)));
                self.ink
                    .tri(lip[i], nose, lip[j], self.glow(tint * (0.12 + 0.21 * heat)));
            }
        };
        jet(bore, side, width, reach);
        if brake {
            for sign in [-1., 1.] {
                let vent = (side * sign - bore * 0.14).normalize();
                jet(
                    vent,
                    Vec3::Y,
                    width * 0.53,
                    reach * (0.67 + 0.13 * sign * shot.seed),
                );
                let t = 1. - fade;
                air.billow(
                    muzzle + (vent * (0.88 + 1.6 * t) + Vec3::Y * t * 0.53) * radius,
                    radius * (0.86 + 1.6 * t),
                    vec3(0.66, 0.58, 0.45),
                    0.64 * fade.sqrt(),
                    Some(sign * (shot.seed * 7. + t)),
                );
            }
        }
    }

    // Flame travels as a series of rolling folds around a continuous hot
    // core. Both ends stay fixed while the plume roils in world space.
    pub(super) fn flame_stream(
        &mut self,
        shot: &Shot,
        muzzle: Vec3,
        end: Vec3,
        air: &mut atmosphere::Air,
    ) {
        let span = end - muzzle;
        let Some(axis) = span.try_normalize() else {
            return;
        };
        let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(axis);
        let fade = ((1. - shot.age / FLAME_DURATION) * 2.2).clamp(0., 1.);
        let radius = (span.length() * 0.051)
            .min(3.1 * self.g.scale())
            .clamp(4.2 * self.pixel, 21. * self.pixel)
            .min(span.length() * 0.16);
        let phase = shot.age * 36. + shot.seed * std::f32::consts::TAU;
        let radial = std::array::from_fn::<_, 8, _>(|i| {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            side * c + up * s
        });
        // Give shared vertices the same heat on each side of a seam.
        let mut last = [(muzzle, self.glow(WHITE * fade)); 8];
        for i in 1..=24 {
            let u = i as f32 / 24.;
            let (s, c) = (u * 24. - phase).sin_cos();
            let swell = radius * (0.1 + u) * fade.sqrt();
            let centre = muzzle
                + span * u
                + (up * (0.8 + 0.38 * c) + side * (s * 0.35)) * (swell * (1. - u));
            let width = swell * (0.67 + 0.17 * s) * ((1. - u) * 22.).min(1.);
            let hot = vec3(4.1, 2.36 - 1.56 * u, 0.39 - 0.36 * u);
            let rim = vec3(1.55, 0.28 - 0.18 * u, 0.025);
            let ring = std::array::from_fn::<_, 8, _>(|j| {
                let (ripple, roll) = (u * 42. + j as f32 * 2.3 - phase * 1.4).sin_cos();
                let p = centre + (radial[j] * (1. + 0.37 * ripple) + axis * 0.33 * roll) * width;
                let front = radial[j].dot(self.eye).abs();
                let flicker = (phase - 31. * u + j as f32 * 2.3).sin();
                let colour =
                    rim.lerp(hot, front.powi(3)) * ((0.9 + 0.23 * c + 0.21 * flicker) * fade);
                (p, self.glow(if i == 24 { hot * fade } else { colour }))
            });
            for j in 0..8 {
                let k = (j + 1) % 8;
                self.ink.colored_quad([last[j], last[k], ring[k], ring[j]]);
            }
            last = ring;
            if i % 2 == 0 {
                let drift = up * (0.41 + 0.35 * c) + side * 0.46 * s;
                air.billow(
                    centre + drift * swell,
                    swell * (2.15 + 0.36 * c),
                    self.glow(rim.lerp(hot, 0.24 + 0.18 * s)),
                    fade * 0.7,
                    Some(phase * 0.41 - 11. * u),
                );
            }
        }
    }

    pub(super) fn projectile(
        &mut self,
        event: u32,
        shot: &Shot,
        end: Vec3,
        air: &mut atmosphere::Air,
    ) {
        let src = shot.launch.unit;
        let (origin, k) = self.contact(src.pos, Some(src));
        let flyby = match shot.flight {
            Flight::Missile { flyby, .. } => flyby,
            _ => None,
        };
        let aim = flyby
            .map(|f| self.contact(f.target.pos, Some(f.target)).0)
            .unwrap_or(end);
        let span = aim - origin;
        let artillery = matches!(shot.flight, Flight::Shell { .. });
        if !artillery && span.length() < 3. * self.pixel || shot.flight.travel() <= 0. {
            return;
        }
        // A pixel-sized muzzle offset would change the speed and ground
        // position of a shell as the player zooms during its flight.
        // For direct fire, launch from the same animated tip as the flash.
        // Indirect paths and their ground visibility stay in world metres.
        let barrel = if matches!(
            shot.flight,
            Flight::Burst { .. } | Flight::Missile { .. } | Flight::Bomb
        ) {
            // Cache the launch in world space, without the camera's depth bias.
            let bias = self.eye * 1.02;
            air.launch_tip(event, self.muzzle(shot.launch).map(|tip| tip - bias))
                .map(|tip| tip + bias)
        } else {
            None
        };
        let start = if let Some(tip) = barrel {
            if (end - tip).dot(span) <= 0. {
                // At point-blank range the muzzle may already cover the target.
                return;
            }
            tip
        } else if artillery {
            origin
        } else {
            origin + span.normalize() * (1.45 * k).min(span.length() * 0.1)
        };
        let mut path = Trajectory::new(start, end, shot.flight, self.g.scale());
        if let Some(pass) = flyby {
            path.flyby(pass, aim, self.g.scale());
        }
        let progress = shot.age / shot.flight.travel();
        match shot.flight {
            Flight::Missile { .. } => self.missile(path, shot, progress, air),
            Flight::Shell { kind, .. } => {
                let bias = self.eye * 1.02;
                let friendly = self.g.view.state.side(src.owner) == self.g.team();
                let observed = self
                    .muzzle(shot.launch)
                    .filter(|_| shot.age <= 0.12)
                    .map(|tip| {
                        // Models are drawn from the nose back to the exhaust.
                        let length = if matches!(kind, ShellKind::Missile | ShellKind::Rocket) {
                            self.rocket_length()
                        } else {
                            self.shell_length()
                        };
                        tip - bias + path.direction(0.) * length
                    });
                if let Some(nose) = air.launch_tip(event, observed) {
                    path.departure =
                        (nose + bias - origin).clamp_length_max(path.span.length() * 0.13);
                }
                if !models::Kind::Battery.uses_icon(self.metres_per_pixel)
                    && !matches!(kind, ShellKind::Plasma | ShellKind::Ion)
                {
                    let length = if matches!(kind, ShellKind::Missile | ShellKind::Rocket) {
                        self.rocket_length()
                    } else {
                        0.
                    };
                    self.trail(path, shot, length, air);
                }
                let position = path.at(progress);
                if progress < 1.
                    && (friendly
                        || self.g.state().observes_ground(
                            self.g.team(),
                            self.shell_ground(path.world(progress)),
                        ) && self
                            .g
                            .state()
                            .observes_ground(self.g.team(), self.shell_ground(position)))
                {
                    self.artillery_round(kind, position, path.direction(progress), shot.age);
                }
            }
            Flight::Bomb => {
                if progress < 1. {
                    self.bomb_model(path.at(progress), path.direction(progress));
                }
            }
            Flight::Burst { tracers: count, .. } => {
                self.trail(path, shot, 0., air);
                for i in 0..count {
                    let t = (shot.age - i as f32 * TRACER_INTERVAL) / shot.flight.travel();
                    if (0.0..1.0).contains(&t) {
                        let nose = path.at(t);
                        let clearance = barrel.map_or(f32::INFINITY, |tip| nose.distance(tip));
                        if clearance > self.pixel * 0.25 {
                            self.direct_round(
                                nose,
                                path.direction(t),
                                shot.kind,
                                shot.age,
                                clearance,
                            );
                        }
                    }
                }
            }
            Flight::Instant => {}
        }
    }

    // Undo the depth bias along the eye ray before checking ground sight.
    fn shell_ground(&self, p: Vec3) -> Point {
        ((p - self.eye * 1.02).xz() / self.g.scale()).to_array()
    }

    fn trail(&self, path: Trajectory, shot: &Shot, length: f32, air: &mut atmosphere::Air) {
        // Match the atmosphere's near-camera cutoff and cap work per round.
        if self.g.metres_per_pixel() >= 3.5 {
            return;
        }
        let enemy_shell = matches!(shot.flight, Flight::Shell { .. })
            && self.g.view.state.side(shot.launch.unit.owner) != self.g.team();
        let visible = |p| {
            !enemy_shell
                || self
                    .g
                    .state()
                    .observes_ground(self.g.team(), self.shell_ground(p))
        };
        let travel = shot.flight.travel();
        let progress = (shot.age / travel).min(1.);
        // Use the authoritative ground path for trails on partial enemy reports.
        let path = if enemy_shell {
            Trajectory {
                departure: Vec3::ZERO,
                ..path
            }
        } else {
            path
        };
        let mut nozzle = progress;
        if length > 0. {
            // Sample backwards from the motor along the same arc as the model,
            // including the turn after a near miss. Stop at the first unseen point.
            let speed = path
                .at(progress + 0.005)
                .distance(path.at(progress - 0.005))
                * 100.;
            nozzle -= length / speed.max(self.pixel);
            let cooling = (shot.age - travel).max(0.) / SMOKE_FADE;
            if nozzle <= 0. || shot.age >= travel + SMOKE_FADE {
                return;
            }
            let span = nozzle.min((1. - cooling) * SMOKE_FADE / travel);
            let width = (length * 0.065).max(self.pixel);
            let samples = (0..=24).map(|i| {
                let t = progress - span * i as f32 / 24.;
                let axis = path.direction(t);
                let p = path.at(t) - axis * length;
                let age = cooling + (progress - t) * travel / SMOKE_FADE;
                let across = axis.cross(self.eye).normalize_or_zero();
                (
                    p,
                    across * width * (1. + age * 2.5),
                    0.82 * (1. - age).powi(2),
                )
            });
            air.missile_trail(samples.take_while(|&(p, _, _)| visible(p)));
        }
        path.wisps(
            shot.kind,
            self.pixel,
            nozzle,
            shot.seed,
            shot.age - travel,
            |p, radius, alpha| {
                if visible(p) {
                    // A faint smoky halo leaves the white motor trail readable.
                    air.exhaust(p, radius, if length > 0. { alpha * 0.16 } else { alpha });
                }
            },
        );
    }

    fn missile(&mut self, path: Trajectory, shot: &Shot, t: f32, air: &mut atmosphere::Air) {
        let distance = path.turn.map_or(path.span.length(), |turn| {
            turn.approach[3].distance(path.start) + turn.departure[0].distance(turn.departure[3])
        });
        // Direct-fire seekers have to fit through a tight turn. Keep the
        // full length for artillery rockets on long, open trajectories.
        let size = (17. * self.pixel + 9. * self.g.scale())
            .min(39. * self.pixel)
            .min(distance * 0.32);
        self.trail(path, shot, size, air);
        if t >= 1. {
            return;
        }
        let nose = path.at(t);
        // The exhaust extends a quarter of a body length behind the fins.
        // Reveal it with the round as it clears the selected tube.
        let size = size.min(nose.distance(path.start) * 0.78);
        if size < self.pixel * 0.25 {
            return;
        }
        self.rocket_model(
            nose,
            path.direction(t),
            size,
            shot.kind == Sound::Missile,
            shot.age,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISSILE: Flight = Flight::Missile {
        seconds: 1.,
        flyby: None,
    };

    #[test]
    fn a_long_range_missile_keeps_a_visible_trail_through_the_turn() {
        let target = CombatUnit {
            id: 2,
            owner: 1,
            pos: [2800., 0.],
            airborne: true,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "vanguard_raven_hunter")
                .unwrap(),
        };
        let flyby = crate::feedback::Flyby {
            target,
            forward: Vec2::X,
            side: Vec2::Y,
            pass: 0.5,
            crash: [2788., -18.],
        };
        let mut path = Trajectory::new(Vec3::ZERO, vec3(2788., 0., -18.), MISSILE, 1.);
        path.flyby(flyby, vec3(2800., 46., 0.), 1.);
        let mut length = 0_f32;
        let tip = path.at(0.8);
        path.wisps(Sound::Missile, 0.2, 0.8, 0.5, 0., |p, _, opacity| {
            if opacity > 0.08 {
                length = length.max(tip.distance(p));
            }
        });
        assert!(length > 12., "only {length:.1} m of trail at the turn");
    }

    #[test]
    fn smoke_lingers_on_the_arc_and_fades_by_weapon() {
        let path = Trajectory::new(Vec3::ZERO, Vec3::Z * 250., MISSILE, 1.);
        let wisps = |kind, age: f32| {
            let mut samples = Vec::new();
            path.wisps(kind, 1., age.min(1.), 0.25, age - 1., |p, _, alpha| {
                samples.push((p, alpha))
            });
            samples
        };
        for kind in [Sound::Rifle, Sound::Energy, Sound::Lance, Sound::Bomb] {
            assert!(wisps(kind, 0.5).is_empty());
        }
        // A close-up of a long flight should show a continuous, readable
        // trail, including smoke more than 200 pixels behind the motor.
        let mut extent = 0_f32;
        let long = Trajectory::new(Vec3::ZERO, Vec3::X * 720., MISSILE, 1.);
        long.wisps(Sound::Missile, 1., 0.8, 0.5, 0., |p, _, alpha| {
            if alpha > 0.08 {
                extent = extent.max(720. * 0.8 - p.x);
            }
        });
        assert!(extent > 200.);
        let earlier = wisps(Sound::Missile, 0.6);
        let later = wisps(Sound::Missile, 0.65);
        assert!(later.len() <= 32);
        assert!(later.iter().all(|(p, _)| (0.0..=162.5).contains(&p.z)));
        assert!(
            later
                .iter()
                .any(|(p, alpha)| p.z == earlier[0].0.z && *alpha < earlier[0].1)
        );
        assert!(wisps(Sound::Cannon, 1.11).is_empty());
        assert!(!wisps(Sound::Mortar, 1.11).is_empty());
        assert!(wisps(Sound::Artillery, 1.3).is_empty());
        assert!(!wisps(Sound::Missile, 1.3).is_empty());
        assert!(wisps(Sound::Missile, 1.43).is_empty());
    }

    #[test]
    fn long_range_rounds_keep_their_arc_and_follow_its_tangent() {
        for kind in [
            ShellKind::Mortar,
            ShellKind::Plasma,
            ShellKind::Howitzer,
            ShellKind::Rocket,
            ShellKind::Missile,
            ShellKind::Ion,
        ] {
            let path = Trajectory::new(
                Vec3::ZERO,
                Vec3::X * 4000.,
                Flight::Shell { kind, seconds: 4. },
                1.,
            );
            let apex = path.at(0.5);
            let height = match kind {
                ShellKind::Mortar | ShellKind::Plasma => 1400.0..2000.,
                ShellKind::Howitzer => 400.0..750.,
                _ => 50.0..350.,
            };
            assert!(height.contains(&apex.y), "{kind:?} apex {apex:?}");
            assert_eq!(apex.x, 2000.);
            assert!(path.direction(0.).y > 0.);
            assert_eq!(path.direction(0.5), Vec3::X);
            assert!(path.direction(1.).y < 0.);
            for t in [0.2, 0.8] {
                let tangent = (path.at(t + 0.01) - path.at(t - 0.01)).normalize();
                assert!(path.direction(t).abs_diff_eq(tangent, 1e-4));
            }
        }
    }

    #[test]
    fn a_mortar_lofts_higher_than_artillery_and_a_bomb_accelerates_downwards() {
        let start = vec3(0., 3., 0.);
        let end = vec3(300., 0., 15.);
        let arc = |kind| Trajectory::new(start, end, kind, 1.);
        let mortar = arc(Flight::Shell {
            kind: ShellKind::Mortar,
            seconds: 1.,
        });
        let howitzer = arc(Flight::Shell {
            kind: ShellKind::Howitzer,
            seconds: 1.,
        });
        let rocket = arc(MISSILE);
        let plane = start + Vec3::Y * 90.;
        let bomb = Trajectory::new(plane, end, Flight::Bomb, 1.);
        assert!(mortar.at(0.5).y > howitzer.at(0.5).y);
        assert!(howitzer.at(0.5).y > rocket.at(0.5).y);
        assert!(rocket.at(0.5).y > arc(Flight::Instant).at(0.5).y);
        assert!(mortar.direction(1.).y < howitzer.direction(1.).y);
        assert!(bomb.at(0.5).y < plane.y && bomb.at(0.5).y > plane.y * 0.6);
        for flight in [mortar, howitzer, rocket, bomb] {
            assert!(flight.at(1.).abs_diff_eq(end, 1e-4));
            assert!(flight.direction(1.).y < 0.);
        }
    }

    fn cannon(age: f32) -> Shot {
        let unit = CombatUnit {
            id: 9,
            owner: 0,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            pos: [0., 0.],
            airborne: false,
        };
        Shot {
            launch: Launch::new(unit, 0),
            tick: 1,
            flight: Flight::Burst {
                tracers: 1,
                seconds: 0.15,
            },
            kind: Sound::Cannon,
            age,
            seed: 0.3,
        }
    }

    #[test]
    fn rocket_salvo_starts_ahead_of_the_launcher_deck() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(104.);
        g.focus_point([0., 0.]);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let mut shot = cannon(0.01);
        shot.flight = Flight::Shell {
            kind: ShellKind::Rocket,
            seconds: 3.,
        };
        shot.launch.unit.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_barrage_launcher")
            .unwrap();
        let unit = shot.launch.unit;
        let muzzle = painter.contact(unit.pos, Some(unit)).0 + vec3(11., 5., 2.) * g.scale();
        painter.muzzles.insert((unit.id, 0), muzzle.into());
        let mut air = atmosphere::Air::default();
        air.begin(&g, 0.);
        painter.projectile(11, &shot, muzzle + Vec3::X * 180. * g.scale(), &mut air);
        painter.ink.finish(&mut mesh);
        let p = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(
            p.iter().any(|v| v[0] > muzzle.x),
            "rocket emerged inside the hull"
        );
    }

    #[test]
    fn the_cannon_pressure_jets_stay_on_the_bore_as_the_camera_turns() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        let shot = cannon(0.014);
        let mut draw = |yaw| {
            g.yaw = yaw;
            g.zoom = g.zoom_for_width(120.);
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(&g, &mut mesh);
            let tip = painter.contact([0., 0.], Some(shot.launch.unit)).0;
            painter.muzzles.insert((shot.launch.unit.id, 0), tip.into());
            painter.fire(
                &shot,
                Some(tip + Vec3::X * g.scale() * 60.),
                true,
                &mut default(),
            );
            painter.ink.finish(&mut mesh);
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .map(|&v| (Vec3::from(v) - tip) / g.scale())
                .collect::<Vec<_>>()
        };
        let shot = draw(0.);
        assert!(shot.iter().any(|p| p.x > 2.));
        assert!(shot.iter().any(|p| p.z > 2.));
        assert!(shot.iter().any(|p| p.z < -2.));
        let turned = draw(1.56);
        assert_eq!(shot.len(), turned.len());
        assert!(
            shot.iter()
                .zip(turned)
                .all(|(a, b)| a.abs_diff_eq(b, 0.001))
        );
    }

    #[test]
    fn direct_missile_exhaust_clears_the_animated_launcher() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(120.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let mut shot = cannon(0.01);
        shot.flight = MISSILE;
        shot.kind = Sound::Missile;
        let unit = shot.launch.unit;
        let tip = painter.contact(unit.pos, Some(unit)).0 + vec3(6., 3., 0.) * g.scale();
        painter.muzzles.insert((unit.id, 0), tip.into());
        painter.projectile(1, &shot, tip + Vec3::X * 100. * g.scale(), &mut default());
        painter.ink.finish(&mut mesh);
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(!points.is_empty());
        assert!(points.iter().all(|v| v[0] >= tip.x));
    }

    #[test]
    fn direct_cannon_round_starts_clear_of_the_animated_muzzle() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(104.);
        g.focus_point([0., 0.]);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let shot = cannon(0.005);
        let unit = shot.launch.unit;
        let muzzle = painter.contact(unit.pos, Some(unit)).0 + vec3(11., 3., 0.) * g.scale();
        painter.muzzles.insert((unit.id, 0), muzzle.into());
        let mut air = atmosphere::Air::default();
        air.begin(&g, 0.);
        let target = muzzle + Vec3::X * 40. * g.scale();
        painter.projectile(1, &shot, target, &mut air);
        painter.ink.finish(&mut mesh);
        let p = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(!p.is_empty());
        assert!(p.iter().all(|v| v[0] > muzzle.x - 0.05 * g.scale()));

        // The shooter can turn or leave sight while a tracer is in flight.
        let expected = p.to_vec();
        air.begin(&g, 0.);
        let mut next = Painter::begin(&g, &mut mesh);
        next.projectile(1, &shot, target, &mut air);
        next.ink.finish(&mut mesh);
        let actual = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert_eq!(actual.len(), expected.len());
        for (a, b) in actual.iter().zip(expected) {
            assert!(Vec3::from(*a).abs_diff_eq(Vec3::from(b), 1e-5));
        }
    }

    #[test]
    fn target_inside_the_barrel_does_not_send_a_round_back_through_the_turret() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(104.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let shot = cannon(0.06);
        let unit = shot.launch.unit;
        let origin = painter.contact(unit.pos, Some(unit)).0;
        painter
            .muzzles
            .insert((unit.id, 0), (origin + Vec3::X * 11. * g.scale()).into());
        painter.projectile(1, &shot, origin + Vec3::X * 8. * g.scale(), &mut default());
        painter.ink.finish(&mut mesh);
        assert_eq!(mesh.count_vertices(), 0);
    }
}
