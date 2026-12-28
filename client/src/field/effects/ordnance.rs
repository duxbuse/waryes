//! Small solid models in the combat mesh. Profiles run from base to nose.
//! All dimensions except the overall scale are fractions of body length.
use super::*;

const STEEL: Vec3 = vec3(0.085, 0.115, 0.16);
const SILVER: Vec3 = vec3(0.72, 0.81, 0.88);
const COPPER: Vec3 = vec3(0.97, 0.37, 0.07);
const BRASS: Vec3 = vec3(0.98, 0.67, 0.18);
const PAINT: Vec3 = vec3(0.24, 0.32, 0.22);
const RED: Vec3 = vec3(0.92, 0.055, 0.015);
const IVORY: Vec3 = vec3(0.89, 0.88, 0.76);
const SIDES: usize = 12;

struct Body {
    base: Vec3,
    axis: Vec3,
    radial: [Vec3; SIDES],
    length: f32,
}

impl Body {
    fn new(nose: Vec3, axis: Vec3, length: f32) -> Self {
        let axis = axis.try_normalize().unwrap_or(Vec3::X);
        // A world-space frame keeps the fins fixed to the round as the camera turns.
        let right = axis.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(axis);
        let radial = std::array::from_fn(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
            right * c + up * s
        });
        Self {
            base: nose - axis * length,
            axis,
            radial,
            length,
        }
    }

    fn at(&self, x: f32, offset: Vec3) -> Vec3 {
        self.base + (self.axis * x + offset) * self.length
    }

    // Revolve a piecewise profile. The colour at each station covers
    // the section leading into it. Equal axial coordinates form end caps.
    fn casing(&self, p: &mut Painter<'_>, profile: &[(f32, f32, Vec3)]) {
        let light = (p.rotation * UP + p.eye * 0.55 - p.rotation * Vec3::X * 0.4).normalize();
        let half = (light + p.eye).normalize();
        let stride = if self.length < 14. * p.pixel { 2 } else { 1 };
        for i in (0..SIDES).step_by(stride) {
            let a = self.radial[i];
            let b = self.radial[(i + stride) % SIDES];
            let radial = (a + b).normalize();
            for pair in profile.windows(2) {
                let (x, r, _) = pair[0];
                let (y, s, paint) = pair[1];
                let n = (radial * (y - x) + self.axis * (r - s)).normalize_or_zero();
                let shade = 0.22 + 0.78 * n.dot(light).max(0.);
                let shine = n.dot(half).max(0.).powi(22);
                let colour = if paint.max_element() > 1. {
                    paint
                } else {
                    (paint * shade + SILVER * shine * 0.55).min(Vec3::ONE)
                };
                let left = self.at(x, a * r);
                let right = self.at(y, b * s);
                if r > 0. {
                    p.ink.tri(left, self.at(x, b * r), right, colour);
                }
                if s > 0. {
                    p.ink.tri(left, right, self.at(y, a * s), colour);
                }
            }
        }
    }

    fn fins(&self, p: &mut Painter<'_>, root: f32, reach: f32, chord: f32, colour: Vec3) {
        for i in (0..SIDES).step_by(3) {
            let radial = self.radial[i];
            let edge = self.axis.cross(radial) * self.length * 0.014;
            let face = [
                self.at(0., radial * root),
                self.at(-0.02, radial * reach),
                self.at(chord * 0.38, radial * reach),
                self.at(chord, radial * root),
            ];
            for sign in [-1., 1.] {
                let [a, b, c, d] = face.map(|v| v + edge * sign);
                p.ink.quad(a, b, c, d, colour);
            }
            for j in 0..4 {
                let (a, b) = (face[j], face[(j + 1) % 4]);
                p.ink.quad(
                    a - edge,
                    a + edge,
                    b + edge,
                    b - edge,
                    if j == 1 { SILVER } else { STEEL },
                );
            }
        }
    }

    // A solid ellipsoid with a luminous centre and a coloured outer edge.
    fn emission(
        &self,
        p: &mut Painter<'_>,
        centre: f32,
        half: f32,
        radius: f32,
        rim: Vec3,
        hot: Vec3,
    ) {
        let mut last = [self.at(centre - half, Vec3::ZERO); SIDES];
        // Small tail lights need fewer rings than a plasma core.
        let rings = if radius < 0.1 { 4 } else { 8 };
        for j in 1..=rings {
            let (r, x) = (j as f32 * std::f32::consts::PI / rings as f32).sin_cos();
            let ring = self
                .radial
                .map(|v| self.at(centre - half * x, v * radius * r));
            for i in 0..SIDES {
                let k = (i + 1) % SIDES;
                let a = ring[i] - last[i];
                let b = ring[k] - last[k];
                let normal = (a + b)
                    .cross(self.radial[k] - self.radial[i])
                    .normalize_or_zero();
                let intensity = normal.dot(p.eye).abs().powi(4);
                let colour = p.glow(rim.lerp(hot, intensity));
                if j > 1 {
                    p.ink.tri(last[i], last[k], ring[k], colour);
                }
                if j < rings {
                    p.ink.tri(last[i], ring[k], ring[i], colour);
                }
            }
            last = ring;
        }
    }
}

impl Painter<'_> {
    // The filtered sighting contains the round's tangent and type, even
    // when neither endpoint is visible. Keep the icon in the camera plane.
    fn artillery_icon(&mut self, kind: ShellKind, position: Vec3, axis: Vec3) {
        let forward = (axis - self.eye * axis.dot(self.eye)).normalize_or(self.rotation * Vec3::X);
        let icon = Base {
            p: position,
            x: forward * self.pixel,
            z: forward.cross(self.eye) * self.pixel,
        };
        let backing = Base {
            p: position - self.eye * 0.01,
            ..icon
        };
        backing.arc(&mut self.ink, 6.5, 6.5, 0.0..1., INK);
        let at = |x, z| icon.at(x, z);
        if matches!(kind, ShellKind::Plasma | ShellKind::Ion) {
            let tint = if kind == ShellKind::Ion {
                vec3(1.2, 0.45, 2.)
            } else {
                vec3(0.15, 1.45, 2.)
            };
            let core = Base {
                p: at(1.4, 0.),
                ..icon
            };
            self.ink.tri(at(-5., 0.), at(1., -3.), at(1., 3.), tint);
            core.arc(&mut self.ink, 3.2, 3.2, 0.0..1., tint);
            return;
        }
        let rocket = matches!(kind, ShellKind::Rocket | ShellKind::Missile);
        let radius = if rocket { 1.6 } else { 2.3 };
        let body = if rocket { IVORY } else { GOLD };
        self.ink
            .tri(at(5., 0.), at(1.8, -radius), at(1.8, radius), body);
        self.ink.quad(
            at(1.8, -radius),
            at(1.8, radius),
            at(-2., radius),
            at(-2., -radius),
            body,
        );
        if kind == ShellKind::Howitzer {
            self.ink.quad(
                at(-3., -radius),
                at(-3., radius),
                at(-4.5, radius),
                at(-4.5, -radius),
                IVORY,
            );
        } else {
            // A flared tail distinguishes finned rounds at map scale.
            self.ink.quad(
                at(-2., -1.),
                at(-2., 1.),
                at(-4.4, 3.2),
                at(-4.4, -3.2),
                if rocket { GOLD } else { IVORY },
            );
        }
    }

    pub(super) fn rocket_length(&self) -> f32 {
        (10. * self.g.scale()).clamp(12. * self.pixel, 104. * self.pixel)
    }

    // Launch clearance and the rendered nose use the same length. Limit
    // the magnification of incoming shells beside buildings at close zoom.
    pub(super) fn shell_length(&self) -> f32 {
        (3.2 * self.g.scale()).clamp(10. * self.pixel, 30. * self.pixel)
    }

    pub(super) fn artillery_round(
        &mut self,
        kind: ShellKind,
        position: Vec3,
        axis: Vec3,
        seconds: f32,
    ) {
        if models::Kind::Battery.uses_icon(self.metres_per_pixel) {
            self.artillery_icon(kind, position, axis);
            return;
        }
        // Start near icon size at the transition and grow with the terrain.
        let length = self.shell_length();
        match kind {
            ShellKind::Howitzer => self.shell_model(position, axis, length),
            ShellKind::Mortar => {
                let body = Body::new(position, axis, length);
                body.casing(
                    self,
                    &[
                        (0., 0., INK),
                        (0., 0.065, STEEL),
                        (0.24, 0.065, SILVER),
                        (0.38, 0.145, PAINT),
                        (0.47, 0.17, PAINT),
                        (0.58, 0.17, BRASS),
                        (0.68, 0.16, PAINT),
                        (0.84, 0.11, IVORY),
                        (0.9, 0.065, COPPER),
                        (0.98, 0.052, SILVER),
                        (1., 0., STEEL),
                    ],
                );
                body.fins(self, 0.053, 0.21, 0.27, IVORY);
                body.emission(self, -0.024, 0.053, 0.07, FIRE, WHITE);
            }
            ShellKind::Rocket | ShellKind::Missile => {
                self.rocket_model(
                    position,
                    axis,
                    self.rocket_length(),
                    kind == ShellKind::Missile,
                    seconds,
                );
            }
            ShellKind::Plasma | ShellKind::Ion => {
                self.plasma_model(position, axis, length, seconds, kind == ShellKind::Ion);
            }
        }
    }

    // Recessed base, twin copper driving bands, steel ogive and nose fuze.
    fn shell_model(&mut self, position: Vec3, axis: Vec3, length: f32) {
        let body = Body::new(position, axis, length);
        body.casing(
            self,
            &[
                (0., 0., INK),
                (0., 0.116, STEEL),
                (0.07, 0.157, STEEL),
                (0.08, 0.177, COPPER),
                (0.16, 0.177, BRASS),
                (0.17, 0.158, COPPER),
                (0.21, 0.158, INK),
                (0.22, 0.176, COPPER),
                (0.27, 0.176, BRASS),
                (0.28, 0.16, COPPER),
                (0.58, 0.16, STEEL),
                (0.64, 0.16, IVORY),
                (0.78, 0.133, SILVER),
                (0.89, 0.091, SILVER),
                (0.91, 0.08, INK),
                (0.975, 0.04, COPPER),
                (1., 0., BRASS),
            ],
        );
        body.emission(self, -0.025, 0.057, 0.088, RED, FIRE);
    }

    pub(super) fn bomb_model(&mut self, position: Vec3, axis: Vec3) {
        let body = Body::new(
            position,
            axis,
            (23. * self.pixel + 4. * self.g.scale()).min(70. * self.pixel),
        );
        body.casing(
            self,
            &[
                (0., 0., INK),
                (0., 0.075, STEEL),
                (0.15, 0.085, STEEL),
                (0.31, 0.16, PAINT),
                (0.76, 0.16, PAINT),
                (0.82, 0.156, BRASS),
                (0.92, 0.12, PAINT),
                (0.98, 0.07, PAINT),
                (1., 0., STEEL),
            ],
        );
        body.fins(self, 0.069, 0.21, 0.28, PAINT);
    }

    pub(super) fn rocket_model(
        &mut self,
        position: Vec3,
        axis: Vec3,
        length: f32,
        guided: bool,
        seconds: f32,
    ) {
        let body = Body::new(position, axis, length);
        let paint = if guided { IVORY } else { RED };
        let band = if guided { RED } else { IVORY };
        body.casing(
            self,
            &[
                (0., 0., INK),
                (0., 0.089, INK),
                (0.054, 0.07, STEEL),
                (0.09, 0.106, SILVER),
                (0.19, 0.106, STEEL),
                (0.23, 0.106, band),
                (0.58, 0.106, paint),
                (0.66, 0.106, band),
                (0.69, 0.106, INK),
                (0.79, 0.11, IVORY),
                (0.88, 0.09, IVORY),
                (0.94, 0.059, STEEL),
                (1., 0., STEEL),
            ],
        );
        body.fins(self, 0.09, 0.238, 0.33, if guided { STEEL } else { IVORY });
        if guided {
            for i in (0..SIDES).step_by(3) {
                let v = body.radial[i];
                self.ink.tri(
                    body.at(0.47, v * 0.10),
                    body.at(0.43, v * 0.158),
                    body.at(0.605, v * 0.10),
                    STEEL,
                );
            }
        }
        let burn = 0.21 + 0.035 * (seconds * 43.).sin();
        body.emission(
            self,
            -burn * 0.48,
            burn * 0.56,
            0.067,
            vec3(1.8, 0.18, 0.012),
            WHITE,
        );
    }

    fn plasma_model(&mut self, position: Vec3, axis: Vec3, length: f32, seconds: f32, ion: bool) {
        let body = Body::new(position, axis, length);
        let (rim, corona) = if ion {
            (vec3(0.17, 0.012, 0.8), vec3(1.3, 0.4, 4.))
        } else {
            (vec3(0.01, 0.11, 0.92), vec3(0.025, 1.35, 2.5))
        };
        body.emission(
            self,
            0.68,
            0.32,
            if ion { 0.16 } else { 0.245 },
            rim,
            vec3(1.8, 5., 8.),
        );
        // Two counter-wound filaments curve around the moving core.
        for sign in [-1., 1.] {
            let mut prev = body.base;
            for i in 1..=20 {
                let t = i as f32 / 20.;
                let (s, c) = (seconds * 7. + t * 6.4).sin_cos();
                let offset = (body.radial[0] * c + body.radial[3] * s) * sign;
                let radius = (t * std::f32::consts::PI).sin() * 0.33;
                let next = body.at(t, offset * radius);
                self.ink.line(
                    prev,
                    next,
                    (length * 0.032).max(self.pixel),
                    self.glow(corona),
                );
                prev = next;
            }
        }
    }

    pub(super) fn direct_round(
        &mut self,
        position: Vec3,
        axis: Vec3,
        kind: Sound,
        age: f32,
        clearance: f32,
    ) {
        match kind {
            Sound::Cannon => self.shell_model(
                position,
                axis,
                (16. * self.pixel + 2. * self.g.scale())
                    .min(42. * self.pixel)
                    .min(0.9 * clearance),
            ),
            Sound::Energy => self.plasma_model(
                position,
                axis,
                (17. * self.pixel).min(0.9 * clearance),
                age,
                false,
            ),
            _ => {
                // Small arms keep the one-in-three tracer cadence.
                let body = Body::new(
                    position,
                    axis,
                    ((if kind == Sound::Hull { 12. } else { 8. }) * self.pixel)
                        .min(0.82 * clearance),
                );
                body.casing(
                    self,
                    &[
                        (-0.20, 0., INK),
                        (0., 0.135, self.glow(FIRE)),
                        (0.66, 0.135, BRASS),
                        (1., 0., SILVER),
                    ],
                );
            }
        }
    }
}
