//! The public opening tick drives the entire orbital insertion. A replay
//! seek or late snapshot needs no local particle history or start event.
use super::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const FLIGHT: f32 = 5.;
const DEPLOY: f32 = 1.5;

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(super) struct Arrival {
    // Seconds from touchdown. The array locks into place at the opening.
    age: f32,
    ground: Vec3,
    scale: f32,
}

impl Arrival {
    pub(super) fn at(g: &Game) -> Option<Self> {
        let state = g.state();
        let site = state.relay.as_ref()?;
        let age = (state.tick as i64 - site.opens as i64) as f32 / HZ as f32 + DEPLOY;
        if age < -FLIGHT || state.tick >= site.until || site.resolved {
            return None;
        }
        let scale = g.scale();
        let p = Vec2::from(site.pos) * scale;
        let lift = vehicle_lift(g, site.pos.into()) * scale;
        Some(Self {
            age,
            ground: vec3(p.x, terrain::surface(g, p) + lift, p.y),
            scale,
        })
    }

    // A shallow entry pitches upright under thrust. The final braking
    // burn takes out horizontal velocity before the landing collar hits.
    fn path(&self, age: f32) -> Vec3 {
        let t = (-age).max(0.);
        let altitude = t * (104. * t + 28.);
        self.ground + vec3(-69. * t * t, altitude, -19. * t * t) * self.scale
    }

    fn pose(&self, mut place: impl FnMut(usize, Transform)) {
        let tilt = ease(-self.age / 1.4);
        let rotation =
            Quat::from_rotation_arc(Vec3::Y, vec3(-0.60 * tilt, 1., -0.16 * tilt).normalize())
                * Quat::from_rotation_y(FRAC_PI_4 + tilt * self.age * 0.62);
        let body = Transform::from_translation(self.path(self.age))
            .with_rotation(rotation)
            .with_scale(Vec3::splat(self.scale));
        place(0, body);
        let open = ease((self.age - 0.08) / 1.08);
        for i in 0..4 {
            let axis = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
            let hinge = Transform::from_translation(axis * vec3(0., 3., 9.))
                .with_rotation(axis * Quat::from_rotation_x(0.14 + open * (FRAC_PI_2 - 0.065)));
            place(1, body * hinge);
        }
        let extend = ease((self.age - 0.42) / (DEPLOY - 0.42));
        let sweep = (self.age - DEPLOY).max(0.) * TAU / 9.;
        place(
            2,
            body * Transform::from_xyz(0., 19. + extend * 12., 0.)
                .with_rotation(Quat::from_rotation_y(sweep)),
        );
    }

    pub(super) fn emitting(&self) -> bool {
        self.age < DEPLOY
    }

    pub(super) fn draw(&self, g: &Game, camera: &Transform, ink: &mut Marks) {
        let x = *camera.right();
        let y = *camera.up();
        let age = self.age;
        let quiet = g.settings.reduced_flashes;
        let px = g.metres_per_pixel() * self.scale;
        let hot = vec3(3.6, 1.45, 0.25);
        let ember = vec3(1.8, 0.39, 0.055);
        let floor = self.ground + Vec3::Y * (0.8 * self.scale);
        if age < 0.85 {
            // Sample the same trajectory at earlier times. The wake keeps
            // drifting and thinning after the craft has reached the ground.
            let fade = ease((age + FLIGHT) * 2.) * (1. - ease(age / 0.85));
            for (size, color, alpha) in [
                (2.1, ember, 0.52),
                (0.78, hot, 0.9),
                (0.25, BONE * 3., 0.98),
            ] {
                ink.ribbon(
                    color,
                    (0..=42).map(|i| {
                        let t = i as f32 / 42.;
                        let then = age.min(0.) - 1.35 * t;
                        let p = self.path(then);
                        let axis = (self.path(then - 0.02) - p)
                            .cross(*camera.back())
                            .normalize_or_zero();
                        let width = (13. * self.scale).max(px * 4.)
                            * size
                            * (1. - t)
                            * (1. + age.max(0.) * 3.);
                        (
                            p + Vec3::Y * 12. * self.scale,
                            axis * width,
                            alpha * (1. - t) * fade,
                        )
                    }),
                );
            }
            if !quiet {
                let core = self.path(age) + *camera.back() * 14. * self.scale;
                let radius = (32. * self.scale).max(11. * px);
                for (size, alpha, color) in [
                    (1.9, 0.18, ember),
                    (0.94, 0.43, hot),
                    (0.45, 0.72, BONE * 3.),
                ] {
                    ink.feather(
                        core,
                        x * radius * size,
                        y * radius * size,
                        color,
                        alpha * fade,
                    );
                }
                // Streaks peel away from the hot core. Each one has a fixed
                // launch phase so the plume also plays backwards on a seek.
                for i in 0..24 {
                    let seed = i as f32 * 2.4;
                    let t = (age * 1.45 + seed).rem_euclid(1.);
                    let drift = x * seed.cos() + y * seed.sin();
                    let then = age.min(0.) - 0.56 * t;
                    let tip = self.path(then) + drift * radius * (0.4 + 2.8 * t);
                    let tail = self.path(then - 0.025) - self.path(then) + drift * radius * 0.15;
                    let w = (px * 1.15).max(self.scale * 0.6);
                    let side = tail.cross(*camera.back()).normalize_or_zero() * w;
                    ink.feather(tip, side, tail, hot, (1. - t) * fade);
                }
            }
        }
        if age < 0. {
            return;
        }
        // Dust rolls away from the feet, with a short ballistic spray of
        // incandescent fragments that falls back to the surface.
        let fade = 1. - ease(age / DEPLOY);
        let spread = 1. - (1. - age / DEPLOY).powi(3);
        let radius = self.scale * (12. + 84. * spread);
        if !quiet {
            ink.feather(
                floor,
                Vec3::X * radius * 2.,
                Vec3::Z * radius * 2.,
                hot,
                (1. - ease(age / 0.46)) * 0.78,
            );
        }
        for i in 0..36 {
            let a = i as f32 * 2.4;
            let dir = vec3(a.cos(), 0., a.sin());
            let p = floor + dir * radius * (0.8 + 0.18 * (a * 5.).sin());
            let size = (6. + 22. * spread) * self.scale;
            ink.feather(
                p + Vec3::Y * size * 0.32,
                x * size,
                y * size * 0.78,
                vec3(0.66, 0.51, 0.34),
                fade * 0.56,
            );
            let height = age * (6. + 4. * a.cos() - 7. * age);
            if !quiet && height > 0. {
                let spark = floor
                    + (dir * (14. + age * (43. + 29. * a.sin())) + Vec3::Y * height) * self.scale;
                let r = (self.scale * 1.5).max(px * 1.4);
                ink.feather(spark, x * r, y * r, hot, fade);
            }
        }
    }
}

impl Painter<'_> {
    pub(super) fn relay(
        &mut self,
        art: &Art,
        arrival: &Arrival,
        mut place: impl FnMut(usize, Transform),
    ) {
        arrival.pose(|part, transform| place(art.relay[part], transform));
        if (0.0..DEPLOY).contains(&arrival.age) && !self.g.settings.reduced_flashes {
            let radius = ease(arrival.age / DEPLOY) * isle_rules::RELAY_SIZE * 0.5;
            if radius > 12. {
                self.symbol(arrival.ground.xz(), arrival.scale).arc(
                    &mut self.ink,
                    radius,
                    (2. / arrival.scale * self.pixel).min(radius * 0.2),
                    0.0..1.,
                    BONE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_zones_rewind_one_pull_and_stay_still_on_denial() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let captured = 1215 * HZ;
        let dest = g.map().zones[5].pos;
        g.view.state.relay = Some(isle_rules::Relay {
            side: Some(1),
            until: captured + isle_rules::RELAY_SLIDE_TICKS + isle_rules::RELAY_RESULT_TICKS,
            ..default()
        });
        g.view.state.tick = captured;
        assert_eq!(g.state().zone_position(dest), dest);
        g.view.state.relay.as_mut().unwrap().resolved = true;
        for (elapsed, offset) in [(0, -500.), (30 * HZ, 0.), (31 * HZ, 0.), (15 * HZ, -250.)] {
            g.view.state.tick = captured + elapsed;
            assert_eq!(g.state().zone_position(dest), [dest[0] + offset, dest[1]]);
        }
        g.view.state.relay.as_mut().unwrap().beneficiary = Some(0);
        assert_eq!(g.state().zone_position(dest), dest);
    }

    #[test]
    fn reduced_flashes_keep_the_relay_wake_and_dust_without_the_burst() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        let opens = 600 * HZ;
        g.view.state.relay = Some(isle_rules::Relay {
            opens,
            until: opens + 300 * HZ,
            ..default()
        });
        let count = |g: &Game| {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut ink = Marks::begin(&mut mesh);
            let a = Arrival::at(g).unwrap();
            if a.emitting() {
                a.draw(g, &Transform::IDENTITY, &mut ink);
            }
            ink.finish(&mut mesh);
            mesh.count_vertices()
        };
        for tick in [opens - 4 * HZ, opens - HZ] {
            g.view.state.tick = tick;
            g.settings.reduced_flashes = true;
            let quiet = count(&g);
            g.settings.reduced_flashes = false;
            assert!(quiet > 0 && quiet < count(&g));
        }
        g.view.state.tick = opens;
        assert_eq!(count(&g), 0);
    }

    #[test]
    fn relay_arrives_unfolds_and_rewinds_from_the_public_clock() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let opens = 600 * HZ;
        g.view.state.relay = Some(isle_rules::Relay {
            opens,
            until: opens + 300 * HZ,
            ..default()
        });
        let poses = |g: &Game| {
            let mut poses = vec![];
            if let Some(a) = Arrival::at(g) {
                a.pose(|part, t| poses.push((part, t)));
            }
            poses
        };
        g.view.state.tick = opens - 7 * HZ;
        assert!(poses(&g).is_empty());
        g.view.state.tick = opens - 4 * HZ;
        let falling = poses(&g);
        assert_eq!(falling.len(), 6);
        let land = opens - 3 * HZ / 2;
        g.view.state.tick = land;
        let down = poses(&g);
        assert!(falling[0].1.translation.y > down[0].1.translation.y + g.scale() * 500.);
        g.view.state.tick = opens;
        let ready = poses(&g);
        assert_eq!(down[0], ready[0]);
        assert!(ready[5].1.translation.y > down[5].1.translation.y);
        for i in 1..5 {
            assert_eq!(down[i].1.translation, ready[i].1.translation);
            assert!((down[i].1.rotation * Vec3::Y).y > 0.95);
            assert!((ready[i].1.rotation * Vec3::Y).y.abs() < 0.1);
        }
        g.view.state.tick = opens + HZ;
        assert_ne!(poses(&g)[5], ready[5]);
        g.view.state.tick = opens - 4 * HZ;
        assert_eq!(poses(&g), falling);
        g.view.state.relay.as_mut().unwrap().resolved = true;
        assert!(poses(&g).is_empty());
    }
}
