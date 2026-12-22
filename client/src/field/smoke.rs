//! A terrain footprint stays fixed for the duration of cover. Vapour above
//! it rolls and disperses on the simulation clock, including during replay.
use super::*;

impl Painter<'_> {
    pub(super) fn smoke_launches(&mut self) {
        let scale = self.g.scale();
        let state = self.g.state();
        if self.g.mode == Mode::SmokeGrenade && self.g.can_order() {
            let r = isle_rules::GRENADE_RANGE * scale;
            for u in self
                .g
                .controlled_selection()
                .filter(|u| self.g.state().may_order(u, Command::SmokeGrenade(u.pos)))
            {
                let base = self.symbol(Vec2::from(u.pos) * scale, 1.);
                for i in 0..24 {
                    base.arc(
                        &mut self.ink,
                        r,
                        (1.6 * self.pixel).min(r * 0.3),
                        i as f32 / 24. ..(i as f32 + 0.65) / 24.,
                        BONE,
                    );
                }
            }
        }
        for c in &state.canisters {
            let t = state.tick.saturating_sub(c.launched) as f32 / (c.landing - c.launched) as f32;
            if t >= 1. {
                continue;
            }
            let start = self.ground(Vec2::from(c.origin) * scale) + Vec3::Y * scale * 1.6;
            let end = self.ground(Vec2::from(c.pos) * scale);
            let at = |f: f32| {
                start.lerp(end, f)
                    + self.eye * 1.04
                    + Vec3::Y * (4. * f * (1. - f) * scale * if c.grenade { 6. } else { 3. })
            };
            let p = at(t);
            let axis = (at(t + 0.01) - p).normalize_or(Vec3::X);
            let width = (scale * 0.19).max(self.pixel * 1.65);
            self.ink
                .line(at((t - 0.16).max(0.)), p, self.pixel * 1.4, BONE);
            self.ink.line(
                p - axis * width * 1.8,
                p + axis * width * 1.8,
                width * 2.2,
                INK,
            );
            self.ink.line(
                p - axis * width + self.eye * 0.01,
                p + axis * width + self.eye * 0.01,
                width * 1.45,
                Vec3::splat(0.82),
            );
        }
    }
}

pub(super) fn screens(ink: &mut Marks, g: &Game, camera: &Transform) {
    let state = g.state();
    let scale = g.scale();
    let pixel = g.span() / g.size.x;
    let visible = g.visible_world();
    let right = *camera.right();
    let up = *camera.up();
    for c in &state.smoke {
        if !(c.start..c.end).contains(&state.tick) {
            continue;
        }
        let age = (state.tick - c.start) as f32 / HZ as f32;
        let left = (c.end - state.tick) as f32 / HZ as f32;
        let alpha = (left / 3.).clamp(0.12, 1.);
        let center = Vec2::from(c.pos) * scale;
        let r = (c.radius * scale).max(pixel * 8.);
        if !visible.inflate(r * 1.6).contains(center) {
            continue;
        }
        let p = vec3(center.x, terrain::surface(g, center) + scale, center.y);
        let lift = *camera.back() * 0.24;
        ink.feather(
            p + lift,
            Vec3::X * r * 1.25,
            Vec3::Z * r * 1.25,
            vec3(0.09, 0.12, 0.14),
            0.86 * alpha,
        );
        let seed = center.x * 41. + center.y * 73. + c.start as f32 * 0.013;
        let count = if r < pixel * 22. { 18 } else { 44 };
        let grow = 1. - 0.42 * (-age * 2.8).exp();
        for i in (0..count).rev() {
            let f = (i as f32 + 0.5) / count as f32;
            let phase = seed + i as f32 * 2.39996;
            let drift = phase + 0.14 * (age * 0.57 + phase).sin();
            let dir = Vec2::from_angle(drift);
            let height = (1. - f) * 0.27 + 0.09 + 0.055 * (phase + age * 1.1).sin();

            let pos = p
                + lift
                + vec3(dir.x * f.sqrt() * 0.85, height, dir.y * f.sqrt() * 0.85) * r * grow;
            let size = r * (0.36 + 0.095 * (phase * 3. + age * 0.68).sin()) * grow;
            let light = 0.39 + 0.18 * (phase * 4.3).sin() + height * 1.27 - 0.15 * dir.y;
            let tint = vec3(0.93, 0.97, 1.) * light;
            ink.feather(
                pos,
                right * size,
                up * size * 0.84,
                tint * 0.32,
                0.81 * alpha,
            );
            ink.feather(
                pos + up * size * 0.27,
                right * size * 0.8,
                up * size * 0.8,
                tint,
                0.88 * alpha,
            );
        }
    }
}
