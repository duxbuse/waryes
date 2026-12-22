//! Travel is drawn only between two observations in the same report.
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
    fn new(start: Vec3, end: Vec3, kind: Sound, scale: f32) -> Self {
        let span = end - start;
        let distance = span.xz().length();
        let lift = match kind {
            Sound::Mortar => (distance * 0.38).min(260. * scale),
            Sound::Artillery => (distance * 0.18).min(180. * scale),
            Sound::Missile | Sound::Launcher => (distance * 0.065).min(80. * scale),
            // Horizontal release, then constant downward acceleration.
            Sound::Bomb => (-span.y * 0.25).max(0.),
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
        if span.length() < 3. * self.pixel || shot.flight.travel() <= 0. {
            return;
        }
        let start = origin + span.normalize() * (1.45 * k).min(span.length() * 0.1);
        let mut path = Trajectory::new(start, end, shot.kind, self.g.scale());
        if let Some(pass) = flyby {
            path.flyby(pass, aim, self.g.scale());
        }
        let progress = shot.age / shot.flight.travel();
        match shot.flight {
            Flight::Missile { .. } => self.missile(path, shot, progress, air),
            Flight::Shell(_) => {
                self.trail(path, shot, 0., air);
                if progress < 1. {
                    self.shell(path, shot.kind, progress);
                }
            }
            Flight::Burst { tracers: count, .. } => {
                self.trail(path, shot, 0., air);
                for i in 0..count {
                    let t = (shot.age - i as f32 * 0.042) / shot.flight.travel();
                    if (0.0..1.0).contains(&t) {
                        self.tracer(start, path.span, t, shot.tint());
                    }
                }
            }
            Flight::Instant => {}
        }
    }

    fn shell(&mut self, path: Trajectory, kind: Sound, t: f32) {
        let head = path.at(t);
        let axis = path.direction(t);
        let side = axis.cross(self.eye).try_normalize().unwrap_or(Vec3::X) * self.pixel;
        if kind == Sound::Bomb {
            let tail = head - axis * self.pixel * 14.;
            let fin = tail.lerp(head, 0.3);
            let casing = vec3(0.07, 0.085, 0.09);
            self.ink
                .tri(tail - side * 4., tail + side * 4., fin, casing);
            self.ink.line(fin, head, 5. * self.pixel, casing);
            self.ink
                .line(fin, head, 1.6 * self.pixel, vec3(0.62, 0.56, 0.42));
            return;
        }
        let width = if kind == Sound::Mortar { 2. } else { 2.8 };
        let tail = path.at((t - (38. * self.pixel / path.span.length()).min(0.14)).max(0.));
        let edge = side * width;
        self.ink
            .tri(tail, head - edge, head + edge, self.glow(FIRE));
        self.burst(
            head + self.eye * self.pixel,
            self.pixel * width * 1.6,
            self.glow(WHITE),
            4,
            t,
        );
    }

    fn trail(&self, path: Trajectory, shot: &Shot, nozzle: f32, air: &mut atmosphere::Air) {
        // Match the atmosphere's near-camera cutoff and cap work per round.
        if self.g.metres_per_pixel() >= 3.5 {
            return;
        }
        path.wisps(
            shot.kind,
            self.pixel,
            (shot.age / shot.flight.travel()).min(1.) - nozzle,
            shot.seed,
            shot.age - shot.flight.travel(),
            |p, radius, alpha| air.exhaust(p, radius, alpha),
        );
    }

    fn tracer(&mut self, start: Vec3, path: Vec3, t: f32, tint: Vec3) {
        let axis = path.normalize();
        let width = axis.cross(self.eye).normalize_or_zero() * self.pixel;
        let head = start + path * t;
        let length = (path.length() * 0.19).clamp(12. * self.pixel, 46. * self.pixel);
        let tail = head - axis * length.min(path.length() * t);
        self.ink.tri(
            tail,
            head + width * 1.55,
            head - width * 1.55,
            self.glow(tint),
        );
        let core = self.glow(WHITE);
        let glint = head + self.eye * self.pixel * 0.3;
        self.ink.line(
            tail.lerp(head, 0.38) + self.eye * self.pixel * 0.3,
            glint,
            self.pixel * 1.26,
            core,
        );
        self.ink.tri(
            glint - width,
            glint + width,
            glint + axis * self.pixel * 2.,
            core,
        );
    }

    fn missile(&mut self, path: Trajectory, shot: &Shot, t: f32, air: &mut atmosphere::Air) {
        let seed = shot.seed;
        let scale = self.g.scale();
        let distance = path.turn.map_or(path.span.length(), |turn| {
            turn.approach[3].distance(path.start) + turn.departure[0].distance(turn.departure[3])
        });
        let size = (17. * self.pixel + 9. * scale)
            .min(39. * self.pixel)
            .min(distance * 0.32);
        let speed = if path.turn.is_some() {
            let u = t.min(1.);
            self.pixel
                .max(path.at(u + 0.005).distance(path.at(u - 0.005)) * 100.)
        } else {
            distance
        };
        self.trail(path, shot, size / speed, air);
        if t >= 1. {
            return;
        }
        let axis = path.direction(t);
        let side = axis.cross(self.eye).try_normalize().unwrap_or(Vec3::X);
        let motor = path.at(t) - axis * size;
        let heat = 0.87 + (t * 53. + seed).sin() * 0.13;
        let jet = axis * size * heat;
        let lip = side * size * 0.105;
        self.ink
            .tri(motor + lip, motor - lip, motor - jet, self.glow(FIRE));
        let hot = motor + self.eye * size * 0.04;
        self.ink.tri(
            hot + lip * 0.6,
            hot - lip * 0.6,
            hot - jet * 0.57,
            self.glow(WHITE),
        );
        self.missile_body(motor, axis * size, side * size);
    }

    // A tapered seeker, identification band and cruciform fins. Build into
    // the shared combat mesh so volleys never allocate entities or materials.
    fn missile_body(&mut self, motor: Vec3, forward: Vec3, side: Vec3) {
        let up = side.cross(forward).normalize_or_zero() * side.length();
        let radial = |i: usize| {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            side * c + up * s
        };
        let ceramic = vec3(0.90, 0.91, 0.86);
        let steel = vec3(0.024, 0.034, 0.052);
        let band = vec3(0.94, 0.115, 0.018);
        for i in 0..8 {
            let a = radial(i);
            let b = radial(i + 1);
            let normal = (a + b).normalize_or_zero();
            let light = 0.37
                + 0.63
                    * normal
                        .dot((self.rotation * UP) * 0.8 + self.eye * 0.6)
                        .max(0.);
            let mut section = |back: f32, front: f32, radius: f32, tip: f32, color: Vec3| {
                let p = motor + forward * back;
                let q = motor + forward * front;
                self.ink.quad(
                    p + a * radius,
                    p + b * radius,
                    q + b * tip,
                    q + a * tip,
                    color * light,
                );
            };
            section(0., 0.1, 0.062, 0.091, steel);
            section(0.1, 0.62, 0.091, 0.091, ceramic);
            section(0.62, 0.71, 0.091, 0.091, band);
            section(0.71, 0.87, 0.091, 0.065, ceramic);
            section(0.87, 1., 0.065, 0.012, steel);
            if i % 2 == 0 {
                let root = motor + a * 0.08;
                self.ink.quad(
                    root + forward * 0.07,
                    root - forward * 0.03 + a * 0.16,
                    root + forward * 0.09 + a * 0.16,
                    root + forward * 0.34,
                    steel,
                );
                self.ink.quad(
                    root - forward * 0.03 + a * 0.16,
                    root - forward * 0.06 + a * 0.20,
                    root + forward * 0.03 + a * 0.20,
                    root + forward * 0.09 + a * 0.16,
                    ceramic,
                );
                self.ink.tri(
                    root + forward * 0.48,
                    root + forward * 0.43 + a * 0.077,
                    root + forward * 0.61,
                    steel,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut path = Trajectory::new(Vec3::ZERO, vec3(2788., 0., -18.), Sound::Missile, 1.);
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
        let path = Trajectory::new(Vec3::ZERO, Vec3::Z * 250., Sound::Missile, 1.);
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
        let long = Trajectory::new(Vec3::ZERO, Vec3::X * 720., Sound::Missile, 1.);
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
    fn a_mortar_lofts_higher_than_artillery_and_a_bomb_accelerates_downwards() {
        let start = vec3(0., 3., 0.);
        let end = vec3(300., 0., 15.);
        let arc = |kind| Trajectory::new(start, end, kind, 1.);
        let mortar = arc(Sound::Mortar);
        let howitzer = arc(Sound::Artillery);
        let rocket = arc(Sound::Missile);
        let plane = start + Vec3::Y * 90.;
        let bomb = Trajectory::new(plane, end, Sound::Bomb, 1.);
        assert!(mortar.at(0.5).y > howitzer.at(0.5).y);
        assert!(howitzer.at(0.5).y > rocket.at(0.5).y);
        assert!(rocket.at(0.5).y > arc(Sound::Cannon).at(0.5).y);
        assert!(mortar.direction(1.).y < howitzer.direction(1.).y);
        assert!(bomb.at(0.5).y < plane.y && bomb.at(0.5).y > plane.y * 0.6);
        for flight in [mortar, howitzer, rocket, bomb] {
            assert!(flight.at(1.).abs_diff_eq(end, 1e-4));
            assert!(flight.direction(1.).y < 0.);
        }
    }
}
