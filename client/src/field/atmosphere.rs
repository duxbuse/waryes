//! Near-camera atmosphere. Only current, visible vehicle poses and confirmed
//! impact reports contribute. The transparent mesh never participates in picking.
use super::*;
use std::collections::VecDeque;

const UP: Vec3 = vec3(0., 0.6, -0.8);
const MAX_WAKES: usize = 24;
const MAX_FLASHES: usize = 32;
const VAPOUR: Vec3 = vec3(0.78, 0.89, 1.);

struct Exhaust {
    tick: u32,
    outlets: [Vec3; 2],
}

fn detail(g: &Game) -> f32 {
    if !g.field_open()
        || !g.view.connected
        || g.history.cursor.is_some()
        || g.state().phase != Phase::Playing
        || g.settings.quality == settings::Quality::Low
    {
        return 0.;
    }
    ((3.5 - g.metres_per_pixel()) / 2.7).clamp(0., 1.)
}

#[derive(Default)]
pub(super) struct Air {
    clock: f32,
    detail: f32,
    visible: bool,
    staging: Option<Mesh>,
    contrails: Sightings<VecDeque<Exhaust>>,
    missile_samples: Vec<(Vec3, Vec3, f32)>,
    missile_trails: Vec<std::ops::Range<usize>>,
    wakes: Vec<(Transform, f32, f32, u32)>,
    clouds: Vec<(Vec3, f32, Vec3, f32)>,
    flashes: Vec<(Vec3, f32, Vec3, f32)>,
    reduced: bool,
}

impl Air {
    pub fn begin(&mut self, g: &Game, dt: f32) {
        self.clock = (self.clock + dt).rem_euclid(3600.);
        self.detail = detail(g);
        self.contrails.begin(g, dt);
        self.missile_samples.clear();
        self.missile_trails.clear();
        self.wakes.clear();
        self.flashes.clear();
        self.clouds.clear();
        self.reduced = g.settings.reduced_flashes;
    }

    // Keep all missiles in a single reusable buffer, separate from the smoke budget.
    pub fn missile_trail(&mut self, samples: impl Iterator<Item = (Vec3, Vec3, f32)>) {
        if self.detail == 0. || self.missile_trails.len() >= 64 {
            return;
        }
        let start = self.missile_samples.len();
        self.missile_samples.extend(samples);
        let end = self.missile_samples.len();
        if end > start + 1 {
            self.missile_trails.push(start..end);
        }
    }

    pub fn exhaust(&mut self, p: Vec3, radius: f32, alpha: f32) {
        self.cloud(p, radius, vec3(0.66, 0.64, 0.60), alpha);
    }

    pub fn cloud(&mut self, p: Vec3, radius: f32, tint: Vec3, alpha: f32) {
        if self.detail > 0. && alpha > 0. && self.clouds.len() < 320 {
            self.clouds.push((p, radius, tint, alpha * self.detail));
        }
    }

    pub fn flash(&mut self, floor: Vec3, radius: f32, tint: Vec3, intensity: f32) {
        if self.reduced || self.detail == 0. || intensity <= 0. || self.flashes.len() == MAX_FLASHES
        {
            return;
        }
        self.flashes.push((floor, radius, tint, intensity));
    }

    // Keep tracking a flyby until even its oldest exhaust is offscreen.
    pub fn trail_margin(&self, u: &Unit, metres_per_pixel: f32) -> f32 {
        if self.detail > 0. && u.plane() && !models::Kind::Jet.uses_icon(metres_per_pixel) {
            catalog().units[u.kind].road_mps() / metres_per_pixel
        } else {
            0.
        }
    }

    pub fn jet(&mut self, g: &Game, u: &Unit, body: Transform) {
        if self.detail == 0. {
            return;
        }
        // Sample both engine outlets after the airframe has banked.
        let tick = g.state().tick;
        let outlets = [-0.88, 0.88].map(|z| body.transform_point(vec3(-1.95, 1.1, z)));
        let mut trail = self.contrails.previous.remove(&u.id).unwrap_or_default();
        if let Some(last) = trail.back() {
            if position_jump(u, (outlets[0] - last.outlets[0]).xz() / g.scale()) {
                trail.clear();
            } else if last.tick == tick {
                // Interpolation can update the head several times per simulation tick.
                trail.pop_back();
            }
        }
        while trail.front().is_some_and(|p| tick - p.tick > HZ) {
            trail.pop_front();
        }
        trail.push_back(Exhaust { tick, outlets });
        self.contrails.current.insert(u.id, trail);
    }

    pub fn vehicle(&mut self, u: &Unit, t: Transform, pose: motion::Pose) {
        if self.detail == 0. {
            return;
        }
        let (speed, heading) = pose.travel();
        if self.wakes.len() < MAX_WAKES
            && speed.abs() > 0.07
            && !u.can_fly()
            && !catalog().units[u.kind].can_be_transported
        {
            self.wakes.push((t, speed, heading, u.id));
        }
        // Reserve most of the shared cloud budget for combat reports.
        let (time, idle) = pose.idle(u);
        if idle <= 0. || self.clouds.len() >= 96 || catalog().units[u.kind].skimmer() {
            return;
        }
        use models::Kind::*;
        let vent = match role(u) {
            Battery if motion::dismounted_gun(u) => return,
            Behemoth => vec3(-1.72, 1.35, 0.58),
            Hunter | HunterCommand | HunterLaser | MissileTank => vec3(-1.63, 0.88, 0.55),
            Titan | BastionCommand | BastionHunter | BastionRotary | BastionSiege | Carrier
            | TrackedAA | Battery => vec3(-1.52, 1.55, 0.42),
            Guard | Support | Radar | Array => vec3(-1.68, 0.65, 0.52),
            Base => vec3(1.85, 1.52, -1.45),
            _ => return,
        };
        let source = t.transform_point(vent);
        let jet = if role(u) == Base {
            Vec3::ZERO
        } else {
            t.rotation * Vec3::NEG_X
        };
        let wind = vec3(0.54, 0., 0.84);
        // Vent first, then rise and disperse in the same breeze as the trees.
        // Rebuild only from this frame's visible vehicles, so there is no
        // residual marker for an engine that has disappeared into the fog.
        for i in 0..4 {
            let age = (time * 0.71 + i as f32 * 0.25).fract();
            let drift =
                jet * (1. - (-3. * age).exp()) + Vec3::Y * age * 1.75 + wind * (age * age * 1.28);
            let plume = ((time - age / 0.71) * 3.1).sin();
            let opacity = (0.38 + 0.14 * plume) * (age * 8.).min(1.) * (1. - age).powi(2);
            self.cloud(
                source + drift * t.scale.x,
                (0.22 + age * 0.83) * t.scale.x,
                vec3(0.36, 0.39, 0.43),
                idle * opacity,
            );
        }
    }

    pub fn draw(
        &mut self,
        g: &Game,
        camera: &Transform,
        art: &Art,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands,
        arrival: Option<relay::Arrival>,
    ) {
        let title = g.room == Room::Home && g.settings.quality != settings::Quality::Low;
        let mut enabled = title
            || arrival.is_some()
            || g.field_open() && !g.state().smoke.is_empty()
            || !self.flashes.is_empty()
            || !self.clouds.is_empty()
            || !self.missile_trails.is_empty()
            || self.contrails.current.values().any(|trail| trail.len() > 1)
            || (self.detail > 0. && (!g.feedback.burns.is_empty() || !self.wakes.is_empty()));
        if enabled {
            // Reuse two sets of buffers. A frame with only offscreen burns or
            // imperceptible dust must never upload an empty mesh to Bevy.
            let mesh = self.staging.get_or_insert_with(|| {
                Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            });
            let mut ink = Marks::begin(mesh);
            if title {
                ash(&mut ink, g, camera, self.clock);
            } else {
                let scale = g.scale();
                // The pool of reflected light sits on the terrain below the
                // muzzle or impact. Models and tactical overlays occlude it.
                for &(floor, radius, tint, power) in &self.flashes {
                    // Concentrate the light at the centre, with a soft falloff
                    // even on a bare road where there is no texture to mask it.
                    for (size, weight) in [(1.18, 0.055), (0.77, 0.16), (0.46, 0.31)] {
                        ink.feather(
                            floor + Vec3::Y * scale * 0.5,
                            Vec3::X * radius * size,
                            Vec3::Z * radius * size,
                            tint * 0.61,
                            power * self.detail * weight,
                        );
                    }
                }
                for &(p, radius, tint, alpha) in &self.clouds {
                    ink.feather(
                        p,
                        *camera.right() * radius,
                        *camera.up() * radius,
                        tint,
                        alpha,
                    );
                }
                let view =
                    Rect::from_corners(Vec2::ZERO, g.size).inflate(45. / g.metres_per_pixel());
                for burn in &g.feedback.burns {
                    if burn.age >= 0. && view.contains(g.project(burn.pos)) {
                        let p = Vec2::from(burn.pos) * scale;
                        let point = vec3(p.x, terrain::surface(g, p) + scale * 0.58, p.y);
                        aftermath(
                            &mut ink,
                            point,
                            scale,
                            burn.age,
                            burn.id as f32 * 2.4,
                            self.detail,
                        );
                    }
                }
                smoke::screens(&mut ink, g, camera);
                if let Some(a) = arrival {
                    a.draw(g, camera, &mut ink);
                }
                for range in &self.missile_trails {
                    let samples = self.missile_samples[range.clone()]
                        .iter()
                        .map(|&(p, offset, opacity)| (p, offset, opacity * self.detail));
                    ink.ribbon(VAPOUR, samples);
                }
                for trail in self.contrails.current.values().filter(|t| t.len() > 1) {
                    contrail(&mut ink, g, *camera.forward(), trail, self.detail);
                }
                for &(body, speed, heading, id) in &self.wakes {
                    dust(
                        &mut ink,
                        body,
                        speed,
                        heading,
                        self.clock + id as f32 * 0.53,
                        self.detail,
                    );
                }
            }
            ink.finish(mesh);
            enabled = mesh.count_vertices() > 0;
            if enabled {
                let mut target = meshes.get_mut(&art.haze).expect("atmosphere mesh");
                std::mem::swap(mesh, &mut *target);
            }
        }
        if enabled != self.visible {
            self.visible = enabled;
            commands.entity(art.haze_entity).insert(if enabled {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
    }
}

fn contrail(ink: &mut Marks, g: &Game, forward: Vec3, trail: &VecDeque<Exhaust>, detail: f32) {
    let scale = g.scale();
    let tick = g.state().tick;
    let start_width = 0.8_f32.max(g.metres_per_pixel());
    for side in 0..2 {
        let samples = trail.iter().enumerate().map(|(i, p)| {
            let prev = trail[i.saturating_sub(1)].outlets[side];
            let next = trail[(i + 1).min(trail.len() - 1)].outlets[side];
            let across = forward.cross(next - prev).normalize_or_zero();
            let age = (tick - p.tick) as f32 / HZ as f32;
            let drift = vec3(0.54, 0., 0.84) * (3. * age * age);
            let width = start_width + 3.6 * age;
            let opacity = detail * 0.62 * (1. - age).powi(2);
            (
                p.outlets[side] + drift * scale,
                across * width * scale,
                opacity,
            )
        });
        ink.ribbon(VAPOUR, samples);
    }
}

// Drift across the opening district in the camera plane. The irregular
// spacing and gentle fall are independent of mouse and game movement.
fn ash(ink: &mut Marks, g: &Game, camera: &Transform, time: f32) {
    let pixel = g.span() / g.size.x;
    let right = *camera.right() * pixel;
    let up = *camera.up() * pixel;
    for index in 0..70 {
        let n = index as f32;
        let depth = (n * 0.391).fract();
        let speed = 0.5 + depth;
        let x = ((n * 0.618).fract() * g.size.x + time * speed * 24.).rem_euclid(g.size.x);
        let y =
            ((n * 0.414).fract() * g.size.y + time * speed * 13. + (time * 0.76 + n).sin() * 6.)
                .rem_euclid(g.size.y);
        let p = camera.translation
            + *camera.forward() * 75.
            + right * (x - g.size.x * 0.5)
            + up * (g.size.y * 0.5 - y);
        let r = 0.7 + depth * 1.7;
        let glow = index % 8 == 0;
        let tint = if glow {
            vec3(1.95, 0.72, 0.19)
        } else {
            vec3(0.77, 0.76, 0.68)
        };
        if glow {
            ink.feather(p, right * 8., up * 8., tint, 0.065);
        }
        ink.feather(
            p,
            (right - up * 0.55) * r,
            up * r * 0.72,
            tint,
            0.22 + 0.38 * depth,
        );
    }
}

// The wake is tied to a current pose. A hidden or stationary vehicle
// cannot keep emitting a trail, and reversing moves it to the other end.
fn dust(ink: &mut Marks, body: Transform, speed: f32, heading: f32, time: f32, detail: f32) {
    let k = body.scale.x;
    let axis = Vec2::from_angle(heading);
    let aft = vec3(-axis.x, 0., -axis.y) * speed.signum();
    let side = aft.cross(Vec3::Y);
    let strength = (speed.abs() * 1.65).min(1.) * detail;
    for n in 0..8 {
        let offset = n as f32 / 8.;
        let t = (time * 0.84 + offset).fract();
        let wheel = if n % 2 == 0 { 0.68 } else { -0.68 };
        let r = (0.39 + 0.96 * t) * k;
        let p = body.translation
            + k * (aft * (1.52 + t * 4.2 * strength)
                + side * wheel
                + Vec3::Y * (0.18 + t * 0.85)
                + Vec3::X * (t * t));
        let alpha = (1. - t).powi(2) * (t * 7.).min(1.) * 0.54 * strength;
        ink.feather(p, Vec3::X * r * 1.25, UP * r, vec3(0.49, 0.39, 0.29), alpha);
    }
}

// Wind carries smoke across the strike position. The bearing is deliberately
// unrelated to the shooter. The last traces disperse into a low scorch mark.
fn aftermath(ink: &mut Marks, p: Vec3, m: f32, age: f32, seed: f32, detail: f32) {
    let fade = ((feedback::BURN_LIFETIME - age) / 9.).clamp(0., 1.) * detail;
    if fade <= 0. {
        return;
    }
    let soot = vec3(0.009, 0.008, 0.008);
    ink.feather(p, Vec3::X * m * 10., Vec3::Z * m * 7., soot, 0.91 * fade);
    for i in 0..8 {
        let angle = seed + i as f32 * 2.4;
        let (s, c) = angle.sin_cos();
        let dir = vec3(c, 0., s);
        let at = p + dir * m * (2.1 + 0.21 * i as f32);
        ink.feather(
            at,
            dir * m * 2.9,
            Vec3::Y.cross(dir) * m * 1.25,
            soot,
            0.68 * fade,
        );
    }
    wreck(ink, p, m, seed, fade * (age * 4.).min(1.));
    let heat = ((9. - age) / 6.).clamp(0., 1.) * detail;
    if heat > 0. {
        let ember = vec3(1., 0.29, 0.03);
        for i in 0..5 {
            let a = seed + i as f32 * 4.;
            let h = (1.55 + 0.58 * (age * 5. + a).sin()) * heat;
            let point = p + vec3(2.5 * a.cos(), 1.2, 1.55 * a.sin()) * m;
            ink.feather(
                point + UP * h * m,
                Vec3::X * m * 1.55,
                UP * m * h * 1.7,
                ember,
                heat * 0.94,
            );
        }
    }
    if age >= 16. {
        return;
    }
    let density = ((16. - age) / 7.).min(1.) * detail;
    for i in 0..14 {
        let n = i as f32;
        let t = (age - n * 0.34).rem_euclid(4.76);
        if t > age {
            continue;
        }
        let phase = t / 4.76;
        let drift = vec3(
            t * (1.5 + t * 0.84) + 1.7 * (n + seed + t).sin(),
            t * 4.8 + 1.,
            1.9 * (seed + n * 7.).cos(),
        );
        let r = (4.3 + t * 2.35) * m;
        let opacity = (1. - phase).powi(2) * (t * 3.).min(1.) * density;
        let tint = vec3(0.024, 0.022, 0.025) + Vec3::splat(phase * 0.13);
        ink.feather(
            p + drift * m,
            Vec3::X * r,
            UP * r * 1.16,
            tint,
            0.84 * opacity,
        );
    }
}

// The report keeps a recorded position, not the former vehicle's heading.
// A ruptured shell and scattered plates carry no team colour or unit identity.
fn wreck(ink: &mut Marks, p: Vec3, m: f32, seed: f32, opacity: f32) {
    if opacity < 0.002 {
        return;
    }
    let tilt = seed.sin() * 0.45;
    let x = vec3(tilt.cos(), 0., tilt.sin()) * m;
    let z = x.cross(Vec3::Y);
    let y = Vec3::Y * m;
    let slag = vec3(0.017, 0.014, 0.016);
    let steel = vec3(0.12, 0.103, 0.09);
    let a = p - x * 5.1 - z * 2.1;
    let b = p + x * 4.2 - z * 2.6;
    let c = p + x * 5.1 + z * 1.8;
    let d = p - x * 4.4 + z * 2.5;
    let lip = d + y * 1.6 + x;
    let ridge = p + y * 2.6 - z;
    ink.facet(a, b, ridge, steel * 0.66, opacity);
    ink.facet(a, ridge, lip, steel, opacity);
    ink.facet(b, c, ridge, slag, opacity);
    ink.facet(lip, ridge, c, slag * 1.8, opacity);
    ink.facet(d, lip, c, slag, opacity);
    ink.facet(d, lip, a, slag * 1.6, opacity);
    ink.facet(lip, lip + y * 0.32, c, steel, opacity);
    for i in 0..7 {
        let angle = seed + i as f32 * 2.4;
        let offset = x * angle.cos() + z * angle.sin();
        let side = Vec3::Y.cross(offset);
        let edge = p + offset * (4.6 + 2.1 * angle.sin().abs());
        ink.facet(
            edge,
            edge + side * 2.,
            edge + offset * 1.7 + y * 0.55,
            slag,
            opacity,
        );
        ink.facet(edge, edge + y * 0.56, edge + side * 2., steel, opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jet_scene() -> (App, Unit) {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(600.);
        g.focus_point([0., 0.]);
        let jet = Unit {
            id: 12,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_nova_aa")
                .unwrap(),
            ..default()
        };
        let mut clock = Time::<Real>::default();
        clock.advance_by(std::time::Duration::from_millis(33));
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(clock)
            .insert_resource(g)
            .add_systems(Startup, setup)
            .add_systems(Update, animate);
        (app, jet)
    }

    #[test]
    fn contrails_follow_visible_jets_and_reset_on_lost_contact() {
        let (mut app, jet) = jet_scene();
        let mut frame = |x: Option<f32>| {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.view.state.tick += 2;
            g.view.state.units = x
                .map(|x| Unit {
                    pos: [x, 0.],
                    ..jet.clone()
                })
                .into_iter()
                .collect();
            app.update();
            let world = app.world();
            let art = world.resource::<Art>();
            *world.get::<Visibility>(art.haze_entity).unwrap()
        };
        assert_eq!(frame(Some(0.)), Visibility::Hidden);
        assert_eq!(frame(Some(10.)), Visibility::Visible);
        assert_eq!(frame(None), Visibility::Hidden);
        assert_eq!(frame(Some(60.)), Visibility::Hidden);
        assert_eq!(frame(Some(70.)), Visibility::Visible);
    }

    #[test]
    fn contrails_form_two_soft_fading_tracks_through_a_turn() {
        use bevy::mesh::VertexAttributeValues;
        let (mut app, mut jet) = jet_scene();
        for i in 0..=36 {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.view.state.tick += 2;
            jet.heading = 0.35 - i as f32 * 0.032;
            jet.pos = [
                -100. - 210. * jet.heading.sin(),
                210. * (jet.heading.cos() - 0.85),
            ];
            g.view.state.units = vec![jet.clone()];
            app.update();
        }
        let world = app.world();
        let art = world.resource::<Art>();
        let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
        let VertexAttributeValues::Float32x4(colors) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            panic!()
        };
        let VertexAttributeValues::Float32x3(points) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
        else {
            panic!()
        };
        let n = colors.len() / 2;
        assert_eq!(n, (HZ as usize / 2 + 1) * 3);
        for track in colors.chunks_exact(n) {
            assert_eq!(track[1][3], 0.);
            assert!(track[n - 2][3] > 0.5);
            assert!(
                track
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .all(|row| row[0][3] == 0. && row[2][3] == 0.)
            );
        }
        let head = |i| Vec3::from(points[i]);
        let spacing = head(n - 2).distance(head(2 * n - 2)) / world.resource::<Game>().scale();
        assert!((7.3..7.5).contains(&spacing));
    }

    #[test]
    fn missile_contrail_has_a_bright_core_and_fades_after_impact() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
        let (mut app, _) = jet_scene();
        let mut g = app.world_mut().resource_mut::<Game>();
        let gun = CombatUnit {
            id: 1,
            owner: 0,
            pos: [-280., 0.],
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_centurion_mk3")
                .unwrap(),
        };
        let event = CombatEvent {
            id: 5,
            tick: 1,
            source: Some(Launch::new(gun, 2)),
            impact: Some(Impact {
                pos: [280., 0.],
                unit: None,
                outcome: Outcome::Unaffected,
            }),
        };
        g.feedback.playback(&[event], 0., true);
        let duration = g.feedback.active[0].flight.travel();
        let mut brightness = |age: f32| {
            app.world_mut().resource_mut::<Game>().feedback.active[0].age = age;
            app.update();
            let world = app.world();
            let art = world.resource::<Art>();
            if *world.get::<Visibility>(art.haze_entity).unwrap() == Visibility::Hidden {
                return 0.;
            }
            let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
            let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            colors
                .iter()
                .filter(|c| c[2] > c[0] && c[2] >= 0.95)
                .map(|c| c[3])
                .fold(0., f32::max)
        };
        let flying = brightness(duration * 0.65);
        assert!(flying > 0.5);
        let fading = brightness(duration + feedback::SMOKE_FADE * 0.5);
        assert!(fading > 0. && fading < flying);
        assert_eq!(brightness(duration + feedback::SMOKE_FADE), 0.);
    }

    #[test]
    fn parked_tank_exhaust_freezes_on_pause_and_leaves_with_the_tank() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(300.);
        let unit = Unit {
            id: 12,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            ..default()
        };
        let mut poses = motion::Poses::default();
        let mut air = Air::default();
        let mut sample = |g: &Game| {
            let dt = poses.begin(g, 0.1);
            let pose = poses.update(g, &unit, Vec2::ZERO, dt);
            air.begin(g, dt);
            air.vehicle(&unit, Transform::IDENTITY, pose);
            assert!(air.wakes.is_empty());
            air.clouds.clone()
        };
        for _ in 0..10 {
            sample(&g);
        }
        let before = sample(&g);
        assert!(!before.is_empty());
        assert!(before.iter().all(|(p, ..)| p.x < 0. && p.y > 1.));
        // At least one wisp clears the rear edge of the hull.
        assert!(before.iter().any(|(p, _, _, a)| p.x < -1.87 && *a > 0.04));
        let after = sample(&g);
        assert_ne!(before, after);
        g.paused = true;
        assert_eq!(sample(&g), after);
        air.begin(&g, 0.);
        assert!(air.clouds.is_empty());
    }

    #[test]
    fn offscreen_burns_hide_the_layer_without_uploading_an_empty_mesh() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(300.);
        let pos = [-8020., 0.];
        g.focus_point(pos);
        g.feedback.burns.push_back(feedback::Burn {
            train_owner: None,
            id: 1,
            pos,
            age: 2.,
        });
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(g)
            .add_systems(Startup, setup)
            .add_systems(Update, animate);
        app.update();
        let layer = |app: &App| {
            let world = app.world();
            let art = world.resource::<Art>();
            let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
            (
                *world.get::<Visibility>(art.haze_entity).unwrap(),
                mesh.count_vertices(),
            )
        };
        let (visible, n) = layer(&app);
        assert_eq!(visible, Visibility::Visible);
        assert!(n > 3);
        app.world_mut()
            .resource_mut::<Game>()
            .focus_point([8020., 0.]);
        app.update();
        assert_eq!(layer(&app), (Visibility::Hidden, n));
        app.world_mut().resource_mut::<Game>().focus_point(pos);
        app.update();
        assert_eq!(layer(&app), (Visibility::Visible, n));
    }

    #[test]
    fn solo_pause_freezes_displayed_vehicle_positions_but_online_menus_do_not() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.sim = None;
        g.view.state.phase = Phase::Playing;
        let u = &g.view.state.units[0];
        let id = u.id;
        let old = Vec2::from(u.pos) - Vec2::X;
        g.displayed.insert(id, old);
        g.paused = true;
        let mut clock = Time::<()>::default();
        clock.advance_by(std::time::Duration::from_millis(20));
        let mut app = App::new();
        app.insert_resource(clock)
            .insert_resource(g)
            .init_resource::<UiScale>()
            .add_systems(Update, refresh);
        app.world_mut().spawn(Window::default());
        app.update();
        let mut g = app.world_mut().resource_mut::<Game>();
        assert_eq!(g.displayed[&id], old);
        g.paused = false;
        g.confirm = true;
        app.update();
        let mut g = app.world_mut().resource_mut::<Game>();
        assert_eq!(g.displayed[&id], old);
        g.room = Room::Guest;
        app.update();
        assert!(app.world().resource::<Game>().displayed[&id].x > old.x);
    }

    #[test]
    fn no_dust_on_the_overview_or_from_inactive_units() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(300.);
        g.settings.quality = settings::Quality::High;
        assert!(detail(&g) > 0.9);
        g.zoom = 1.;
        assert_eq!(detail(&g), 0.);
        g.zoom = g.zoom_for_width(300.);
        g.history.cursor = Some(0);
        assert_eq!(detail(&g), 0.);
        g.history.cursor = None;
        g.view.connected = false;
        assert_eq!(detail(&g), 0.);
        g.view.connected = true;
        g.settings.quality = settings::Quality::Low;
        assert_eq!(detail(&g), 0.);
    }

    #[test]
    fn a_visible_barrel_casts_light_under_its_tip_even_with_no_target_report() {
        use isle_rules::{CombatEvent, CombatUnit, Launch};
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.settings.reduced_flashes = false;
        g.zoom = g.zoom_for_width(480.);
        g.focus_point([0., 0.]);
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            pos: [0., 0.],
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
        };
        g.feedback.active.push(feedback::Effect {
            flight: Default::default(),
            event: CombatEvent {
                id: 1,
                tick: 1,
                source: Some(Launch::new(unit, 0)),
                impact: None,
            },
            age: 0.,
        });
        let mut air = Air::default();
        air.begin(&g, 0.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let tip = vec3(8., 4., 1.) * g.scale();
        painter.muzzles.insert(unit.id, tip + OVERLAY * 1.02);
        painter.combat(&mut air);
        assert_eq!(air.flashes.len(), 1);
        assert!(air.flashes[0].0.xz().distance(tip.xz()) < 0.00001);
    }

    #[test]
    fn reflected_light_is_bounded_and_does_not_survive_a_frame_or_reduced_flashes() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(1500.);
        let mut air = Air::default();
        for reduced in [false, true] {
            g.settings.reduced_flashes = reduced;
            air.begin(&g, 0.016);
            assert!(air.flashes.is_empty());
            for _ in 0..100 {
                air.flash(Vec3::ZERO, 10., Vec3::ONE, 0.5);
            }
            assert_eq!(air.flashes.len(), if reduced { 0 } else { MAX_FLASHES });
        }
    }

    #[test]
    fn a_burn_keeps_grounded_fragments_after_the_smoke_clears() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut ink = Marks::begin(&mut mesh);
        aftermath(&mut ink, Vec3::ZERO, 1., 22., 1., 1.);
        ink.finish(&mut mesh);
        let vertices = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(vertices.iter().all(|p| (0.0..=3.).contains(&p[1])));
        assert!(vertices.iter().any(|p| p[1] >= 1.));
    }

    #[test]
    fn smoke_grows_then_disperses_before_the_mark_fades() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut count = |age| {
            let mut ink = Marks::begin(&mut mesh);
            aftermath(&mut ink, Vec3::ZERO, 1., age, 1., 1.);
            ink.finish(&mut mesh);
            let bevy::mesh::VertexAttributeValues::Float32x4(cols) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            assert!(cols.iter().all(|c| (0.0..=1.).contains(&c[3])));
            cols.len()
        };
        let smoke = count(3.);
        let stain = count(22.);
        assert!(smoke > stain && stain > 0);
        assert_eq!(count(46.), 0);
    }
}
