//! Short-lived, unshadowed point lights affect all outdoor PBR materials.
//! Only the current frame's visible effects can request a lamp.
use super::*;

const MAX_LIGHTS: usize = 12;

#[derive(Default)]
pub(super) struct Lights {
    requests: Vec<(PointLight, Transform)>,
    slots: Vec<Entity>,
    active: usize,
    strength: f32,
}

impl Lights {
    pub(super) fn begin(&mut self, detail: f32, reduced: bool) {
        self.requests.clear();
        self.strength = if reduced { 0. } else { detail };
    }

    pub(super) fn add(&mut self, position: Vec3, range: f32, tint: Vec3, power: f32) {
        let power = power * self.strength;
        if power <= 0.001 || range <= 0. {
            return;
        }
        // Set illuminance at half range, in the same order as daylight.
        // Squaring the scene-space range cancels inverse-square attenuation
        // so a miniature battlefield and a full-size map get the same light.
        let intensity = 7500. * std::f32::consts::PI * range * range * power;
        let rgb = tint / tint.max_element().max(0.001);
        let lamp = PointLight {
            color: Color::linear_rgb(rgb.x, rgb.y, rgb.z),
            intensity,
            range,
            radius: range * 0.095,
            ..default()
        };
        let request = (lamp, Transform::from_translation(position));
        if self.requests.len() < MAX_LIGHTS {
            self.requests.push(request);
        } else if let Some(weakest) = self
            .requests
            .iter_mut()
            .min_by(|a, b| a.0.intensity.total_cmp(&b.0.intensity))
            && weakest.0.intensity < intensity
        {
            *weakest = request;
        }
    }

    pub(super) fn burn(&mut self, source: Vec3, size: f32, age: f32, seed: f32) {
        let heat = flame_heat(age);
        if heat > 0. {
            // The initial detonation supplies the first pulse. The fire
            // builds as it clears and follows the vent until fuel runs out.
            let flicker =
                0.43 + 0.065 * (age * 6. + seed).sin() + 0.04 * (age * 9.7 + seed * 2.).sin();
            self.add(
                source + Vec3::Y * size * 0.7,
                size * 7.2,
                vec3(1., 0.24, 0.038),
                flicker * heat * (age * 4.).clamp(0., 1.),
            );
        }
    }

    pub(super) fn sync(&mut self, commands: &mut Commands) {
        let count = self.requests.len();
        for (index, (lamp, pose)) in self.requests.drain(..).enumerate() {
            let components = (lamp, pose, Visibility::Visible);
            if let Some(&slot) = self.slots.get(index) {
                commands.entity(slot).insert(components);
            } else {
                self.slots.push(commands.spawn(components).id());
            }
        }
        for &slot in self.slots.iter().take(self.active).skip(count) {
            commands.entity(slot).insert(Visibility::Hidden);
        }
        self.active = count;
    }
}

pub(super) fn flame_heat(age: f32) -> f32 {
    ((12. - age) / 7.).clamp(0., 1.)
}

impl Air {
    pub(in crate::field) fn spill(&mut self, position: Vec3, range: f32, tint: Vec3, power: f32) {
        self.lights.add(position, range, tint, power);
    }

    #[cfg(test)]
    pub(in crate::field) fn effect_counts(&self) -> (usize, usize, usize) {
        (
            self.clouds.len(),
            self.flashes.len(),
            self.lights.requests.len(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blasts_can_displace_dim_fire_in_a_crowded_frame() {
        let mut lights = Lights::default();
        lights.begin(1., false);
        for i in 0..MAX_LIGHTS + 8 {
            lights.burn(Vec3::X * i as f32, 0.02, 4., 0.);
        }
        let blast = Vec3::Z;
        lights.add(blast, 0.28, Vec3::ONE, 1.);
        assert_eq!(lights.requests.len(), MAX_LIGHTS);
        assert!(
            lights
                .requests
                .iter()
                .any(|(_, pose)| pose.translation == blast)
        );
        lights.begin(1., false);
        lights.burn(Vec3::ZERO, 0.02, 12., 0.);
        assert!(lights.requests.is_empty());
    }

    #[test]
    fn low_quality_replay_and_map_overview_skip_dynamic_lights() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.reduced_flashes = false;
        for (quality, replay, width) in [
            (settings::Quality::Low, None, 100.),
            (settings::Quality::High, Some(0), 100.),
            (settings::Quality::High, None, 12_000.),
        ] {
            g.settings.quality = quality;
            g.zoom = g.zoom_for_width(width);
            g.history.cursor = replay;
            let mut air = Air::default();
            air.begin(&g, 0.);
            air.spill(Vec3::ZERO, 0.18, Vec3::ONE, 1.);
            air.lights.burn(Vec3::ZERO, 0.02, 1., 0.);
            assert!(air.lights.requests.is_empty());
            g.history.cursor = None;
        }
    }

    #[test]
    fn local_lights_reach_surfaces_and_clear_on_the_first_quiet_frame() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.settings.reduced_flashes = false;
        g.zoom = g.zoom_for_width(150.);
        let mut air = Air::default();
        let mut world = World::new();
        let at = vec3(1., 2., 3.);
        for (reduced, power, expected) in [
            (false, 1., 1),
            (false, 0., 0),
            (true, 1., 0),
            (false, 0.5, 1),
        ] {
            g.settings.reduced_flashes = reduced;
            air.begin(&g, 0.016);
            air.spill(at, 0.15, vec3(8., 2., 0.4), power);
            air.lights.sync(&mut world.commands());
            world.flush();
            let mut query = world.query::<(&PointLight, &Transform, &Visibility)>();
            assert_eq!(query.iter(&world).count(), 1);
            let (lamp, pose, visible) = query.single(&world).unwrap();
            assert_eq!(pose.translation, at);
            assert_eq!(lamp.range, 0.15);
            assert!(lamp.intensity > 0. && !lamp.shadow_maps_enabled);
            assert_eq!(usize::from(*visible != Visibility::Hidden), expected);
        }
    }
}
