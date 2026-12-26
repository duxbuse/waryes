//! Full paths use two observed contacts. Partial reports carry only the visible model pose.
//! Missiles can overshoot and turn using only the original snapshot.
use super::*;
use crate::feedback::SMOKE_FADE;

#[derive(Clone, Copy)]
struct Trajectory {
    start: Vec3,
    span: Vec3,
    lift: f32,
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

    fn at(self, t: f32) -> Vec3 {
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
        if self.turn.is_some() {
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
    pub(super) fn projectile(&mut self, shot: &Shot, end: Vec3, air: &mut atmosphere::Air) {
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
        let start = if artillery {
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
                    && (self.g.view.state.side(src.owner) == self.g.team()
                        || self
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
                    let t = (shot.age - i as f32 * 0.042) / shot.flight.travel();
                    if (0.0..1.0).contains(&t) {
                        self.direct_round(path.at(t), path.direction(t), shot.kind, shot.age);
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
        self.rocket_model(
            path.at(t),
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
}
