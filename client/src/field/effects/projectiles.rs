//! Travel is drawn only between two observations in the same report.
//! Never follow a live unit or extrapolate beyond the observed contact.
use super::*;

pub(super) const SMOKE_FADE: f32 = 0.24;

impl Painter<'_> {
    pub(super) fn projectile(&mut self, shot: &Shot, end: Vec3, air: &mut atmosphere::Air) {
        let src = shot.launch.unit;
        let (origin, k) = self.contact(src.pos, Some(src));
        let span = end - origin;
        if span.length() < 3. * self.pixel {
            return;
        }
        let start = origin + span.normalize() * (1.45 * k).min(span.length() * 0.1);
        let path = end - start;
        match shot.flight {
            Flight::Missile(seconds) => {
                self.missile(start, path, shot, seconds, air);
            }
            Flight::Burst(count) => {
                let duration = (0.12 + path.length() / self.g.scale() * 0.00008).min(0.19);
                for i in 0..count {
                    let t = (shot.age - i as f32 * 0.042) / duration;
                    if (0.0..1.0).contains(&t) {
                        self.tracer(start, path, t, shot.tint());
                    }
                }
            }
            Flight::Instant => {}
        }
    }

    fn tracer(&mut self, start: Vec3, path: Vec3, t: f32, tint: Vec3) {
        let axis = path.normalize();
        let width = axis.cross(OVERLAY).normalize_or_zero() * self.pixel;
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
        let glint = head + OVERLAY * self.pixel * 0.3;
        self.ink.line(
            tail.lerp(head, 0.38) + OVERLAY * self.pixel * 0.3,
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

    fn missile(
        &mut self,
        start: Vec3,
        path: Vec3,
        shot: &Shot,
        seconds: f32,
        air: &mut atmosphere::Air,
    ) {
        let seed = shot.seed;
        let t = (shot.age / seconds).min(1.);
        let cooling = ((shot.age - seconds) / SMOKE_FADE).max(0.);
        let scale = self.g.scale();
        let distance = path.length();
        let size = (17. * self.pixel + 9. * scale)
            .min(39. * self.pixel)
            .min(distance * 0.32);
        let lift = Vec3::Y * (distance * 0.065).min(80. * scale);
        let at = |u: f32| start + path * u + lift * (4. * u * (1. - u));
        let axis = (path + lift * (4. - 8. * t)).normalize_or_zero();
        let side = axis.cross(OVERLAY).try_normalize().unwrap_or(Vec3::X);
        let tip = at(t);
        let motor = tip - axis * size;
        // Sample a fixed curve behind the nozzle. Older smoke expands and
        // drifts, staying in place as the missile advances.
        let trail = (size * 7.).min(distance * 0.6);
        for i in 0..24 {
            let offset = i as f32 / 24.;
            let age = offset + cooling;
            let u = t - (size + offset * trail) / distance;
            if u < 0. || age >= 1. {
                break;
            }
            let drift = (u * 67. + seed * 23.).sin() * age;
            let p = at(u) + size * (side * drift * 0.16 + UP * age * age * 0.33);
            air.exhaust(p, size * (0.17 + age * 0.42), 0.67 * (1. - age).powi(2));
        }

        if t >= 1. {
            return;
        }
        let heat = 0.87 + (t * 53. + seed).sin() * 0.13;
        let jet = axis * size * heat;
        let lip = side * size * 0.105;
        self.ink
            .tri(motor + lip, motor - lip, motor - jet, self.glow(FIRE));
        let hot = motor + OVERLAY * size * 0.04;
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
            let light = 0.37 + 0.63 * normal.dot(UP * 0.8 + OVERLAY * 0.6).max(0.);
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
