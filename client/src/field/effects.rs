//! Only the observed parts of a discharge may contribute geometry.
mod craters;
pub(crate) use craters::Craters;
mod impacts;
mod ordnance;
mod projectiles;
use impacts::Strike;

use super::*;
use crate::feedback::{Flight, shot_seed};
use audio::Sound;
use isle_rules::{CombatUnit, Impact, Launch, Outcome, ShellKind};

// The view faces along -OVERLAY. These axes form a disc in screen space.
const UP: Vec3 = vec3(0., 0.6, -0.8);
const FIRE: Vec3 = vec3(8., 2.4, 0.36);
const WHITE: Vec3 = vec3(6., 5.4, 3.2);
const PLASMA: Vec3 = vec3(0.36, 4.8, 8.);

// Use the same weapon slot and catalogue mapping as the mixer. Neither
// direction nor weapon family is available for an unseen discharge.
struct Shot {
    launch: Launch,
    tick: u32,
    kind: Sound,
    flight: Flight,
    age: f32,
    seed: f32,
}

impl Shot {
    fn tint(&self) -> Vec3 {
        if matches!(
            self.flight,
            Flight::Shell {
                kind: ShellKind::Plasma,
                ..
            }
        ) {
            return PLASMA;
        }
        match self.kind {
            Sound::Lance | Sound::Energy => PLASMA,
            Sound::Missile | Sound::Launcher => vec3(8., 1.26, 0.15),
            _ => FIRE,
        }
    }
}

fn direction(turn: f32) -> Vec3 {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    Vec3::X * cos + UP * sin
}

impl Painter<'_> {
    fn screen_direction(&self, turn: f32) -> Vec3 {
        self.rotation * direction(turn)
    }
    fn burst(&mut self, p: Vec3, radius: f32, tint: Vec3, spokes: usize, seed: f32) {
        let step = 1. / spokes as f32;
        for i in 0..spokes {
            let angle = i as f32 * step + seed;
            let a = p + self.screen_direction(angle) * radius * 0.36;
            let b = p + self.screen_direction(angle + step * 0.5) * radius;
            let c = p + self.screen_direction(angle + step) * radius * 0.36;
            self.ink.quad(p, a, b, c, tint);
        }
    }

    // A low-poly puff with a lit crown rather than an opaque rectangular sprite.
    fn puff(&mut self, p: Vec3, radius: f32, tint: Vec3, seed: f32) {
        for i in 0..7 {
            let a = self.screen_direction(seed + i as f32 / 7.);
            let b = self.screen_direction(seed + (i + 1) as f32 / 7.);
            let light = 0.85 + 0.48 * a.dot(self.rotation * UP);
            let lit = self.glow(tint * light);
            self.ink.tri(p, p + a * radius, p + b * radius, lit);
        }
    }

    fn contact(&self, pos: Point, unit: Option<CombatUnit>) -> (Vec3, f32) {
        let (height, size) = unit.map_or((4., 4.), |u| {
            let model = models::classify(&catalog().units[u.kind]);
            let altitude = if u.airborne { model.altitude() } else { 0. };
            (altitude + model.metres(), model.metres())
        });
        let p = self.ground(Vec2::from(pos) * self.g.scale())
            + Vec3::Y * height * self.g.scale()
            + self.eye * 1.02;
        (p, (size * self.g.scale()).max(2. * self.pixel))
    }

    fn glow(&self, tint: Vec3) -> Vec3 {
        if self.g.settings.reduced_flashes {
            tint / tint.max_element().max(1.)
        } else {
            tint
        }
    }

    fn flare_burst(&mut self, burst: isle_rules::FlareBurst) {
        let elapsed = self.g.state().tick.saturating_sub(burst.tick);
        let scale = self.g.scale();
        let origin = Vec2::from(burst.origin) * scale;
        if elapsed >= isle_rules::FlareBurst::DURATION
            || !self.visible.inflate(160. * scale).contains(origin)
        {
            return;
        }
        let model = models::classify(&catalog().units[burst.kind]);
        let release = self.ground(origin)
            + Vec3::Y * (model.altitude() + model.metres()) * scale
            + self.eye * 1.02;
        let age = elapsed as f32 / isle_rules::HZ as f32;
        let fade = (1. - elapsed as f32 / isle_rules::FlareBurst::DURATION as f32).sqrt();
        let radius = (1.25 * scale).max(2.3 * self.pixel) * fade;
        // Pairs peel off in a fan. Keep the leading pair on the same
        // horizontal tracks the simulation uses for diverted missiles.
        for side in [-1., 1.] {
            for i in 0..3 {
                let t = age - i as f32 * 0.055;
                if t < 0. {
                    continue;
                }
                let point = |time: f32| {
                    let drift = Vec2::from(burst.position(time, side * (1. - i as f32 * 0.27)))
                        * scale
                        - origin;
                    let drop = (6. + 3. * i as f32) * time + 4.9 * time * time;
                    release + vec3(drift.x, -drop * scale, drift.y)
                };
                let head = point(t);
                if t > 0. {
                    self.ink.line(
                        point((t - 0.16).max(0.)),
                        head,
                        radius * 0.46,
                        self.glow(FIRE * fade),
                    );
                }
                self.burst(head, radius * 1.8, self.glow(FIRE * fade), 5, side * 0.1);
                self.burst(head, radius, self.glow(WHITE * fade), 5, 0.);
            }
        }
    }

    pub(super) fn combat(&mut self, air: &mut atmosphere::Air) {
        let overview = self.g.metres_per_pixel() > 50.;
        let scale = self.g.scale();
        if !overview {
            for &burst in &self.g.state().flares {
                self.flare_burst(burst);
            }
        }
        let bounds = self.visible;
        let depth = (self.rotation * Vec3::Z).xz();
        let projected = |pos: Point, unit: Option<CombatUnit>| {
            let mut p = Vec2::from(pos);
            // The camera projects vertical lift onto the map at 0.6 / 0.8.
            // An aircraft can still be in shot after the ground below leaves it.
            if let Some(u) = unit.filter(|u| u.airborne) {
                p -= depth * (0.75 * models::classify(&catalog().units[u.kind]).altitude());
            }
            p * scale
        };
        let seconds = self.g.state().tick as f32 / isle_rules::HZ as f32;
        for trace in &self.g.state().shells {
            let position = Vec3::from(trace.position) * scale + self.eye * 1.02;
            self.artillery_round(trace.kind, position, trace.direction.into(), seconds);
        }
        for effect in &self.g.feedback.active {
            let e = effect.event;
            let age = effect.age;
            let seed = shot_seed(e.id);
            let source = e.source.map(|s| projected(s.unit.pos, Some(s.unit)));
            // Only the host can steer a round after launch.
            let impact = effect.visual_impact();
            let target = impact.map(|i| projected(i.pos, i.unit));
            let source_visible = source.is_some_and(|p| bounds.contains(p));
            // The projectile may land just inside the view when its target
            // is beyond an edge. Allow for the largest aircraft miss offset.
            let hit_visible = target.is_some_and(|p| bounds.inflate(42. * scale).contains(p));
            let travelling = match effect.flight {
                _ if overview => effect.artillery_in_flight(),
                Flight::Missile { .. } | Flight::Shell { .. } | Flight::Bomb => {
                    effect.impact_age() < crate::feedback::SMOKE_FADE
                }
                Flight::Burst { tracers, .. } => {
                    tracers > 0 && effect.impact_age() < 0.1 + (tracers - 1) as f32 * 0.042
                }
                Flight::Instant => false,
            };
            // Both contacts may be off camera while a round crosses the view.
            if !(source_visible
                || hit_visible
                || travelling
                    && source.zip(target).is_some_and(|(a, b)| {
                        let rise = match effect.flight {
                            Flight::Shell { kind, .. } => kind.lift(a.distance(b) / scale),
                            Flight::Bomb => 260.,
                            // A missed AA shot can turn outside the line between
                            // the launcher and the eventual impact on the ground.
                            Flight::Missile { flyby: Some(_), .. } => 180.,
                            _ => 80.,
                        };
                        clip(bounds.inflate(rise * scale + 36. * self.pixel), a, b).is_some()
                    }))
            {
                continue;
            }
            let shot = e.source.map(|launch| Shot {
                launch,
                tick: e.tick,
                flight: effect.flight,
                kind: effect.weapon().unwrap_or(Sound::Rifle),
                age,
                seed,
            });
            let strike = impact.map(|hit| Strike::new(self, hit, shot.as_ref(), seed));
            if let Some(s) = &shot
                && (travelling || age < 0.115 && (s.kind.heavy() || !overview))
            {
                let end = strike
                    .filter(|_| travelling || !overview && hit_visible)
                    .map(|point| point.pos);
                if travelling && let Some(end) = end {
                    self.projectile(s, end, air);
                }
                if age < 0.115 && s.launch.stage != isle_rules::ShotStage::Landed {
                    self.fire(s, end, source_visible, air);
                }
            }
            if let (Some(hit), Some(point)) = (impact, strike) {
                if !hit_visible
                    || overview
                        && !matches!(hit.outcome, Outcome::Destroyed | Outcome::Detonation { .. })
                {
                    continue;
                }
                let t = effect.impact_age() / effect.impact_duration();
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                match hit.outcome {
                    Outcome::Detonation { kind, radius } => {
                        let tint = match kind {
                            ShellKind::Plasma => PLASMA,
                            ShellKind::Ion => vec3(2.6, 0.8, 8.),
                            _ => FIRE,
                        };
                        let ground = self.ground(Vec2::from(hit.pos) * scale);
                        let centre = ground + self.eye * 1.02;
                        let radius = f32::from(radius) * scale;
                        let size = (radius * 0.24).max(self.pixel * 4.);
                        air.flash(ground, radius, tint, (1. - 4. * t).max(0.));
                        self.impact(hit, centre, size, t, seed, tint);
                        if radius > 5. * self.pixel && t < 0.65 {
                            self.blast_dust(centre, radius / 2.28, t / 0.65, seed);
                        }
                        continue;
                    }
                    Outcome::Miss => {
                        point.miss(self, air, t);
                        continue;
                    }
                    Outcome::Glance => {
                        point.glance(self, air, t);
                        continue;
                    }
                    Outcome::Unaffected => continue,
                    _ => {}
                }
                let (p, k) = (point.pos, point.size);
                let tint = shot.as_ref().map_or(FIRE, Shot::tint);
                if hit.outcome >= Outcome::Penetration && !hit.unit.is_some_and(|u| u.airborne) {
                    let power = if hit.outcome == Outcome::Destroyed {
                        1.
                    } else {
                        0.44
                    };
                    let ground = self.ground(Vec2::from(hit.pos) * scale);
                    air.flash(ground, k * power * 9., tint, (1. - t * 3.) * power);
                }
                self.impact(hit, p, k, t, seed, tint);
            }
        }
    }

    // Immediate weapons keep their short terminal stroke. Moving rounds
    // draw their own path and share only the muzzle flash.
    fn fire(
        &mut self,
        shot: &Shot,
        end: Option<Vec3>,
        source_visible: bool,
        air: &mut atmosphere::Air,
    ) {
        use Sound::*;
        let src = shot.launch;
        let heavy = shot.kind.heavy();
        let energy = matches!(shot.kind, Energy | Lance);
        let rocket = matches!(shot.kind, Launcher | Missile);
        let life = if rocket {
            0.115
        } else if heavy {
            0.098
        } else {
            0.065
        };
        let fade = 1. - shot.age / life;
        if fade <= 0. || matches!(shot.kind, Melee | Bomb) {
            return;
        }
        let (origin, k) = self.contact(src.unit.pos, Some(src.unit));
        let mut muzzle = self
            .muzzles
            .get(&src.unit.id)
            .copied()
            .filter(|_| src.slot == 0)
            .unwrap_or(origin);
        let tint = self.glow(shot.tint());
        // Limit close-up muzzle bloom so the barrel and first few metres of
        // the round remain visible even on the narrowest inspection camera.
        let radius = (k * if heavy { 2.8 } else { 1.4 })
            .min(self.pixel * if heavy { 29. } else { 14. })
            * fade;
        if let Some(end) = end {
            let dir = (end - origin).normalize_or_zero();
            if muzzle == origin {
                muzzle += dir * (k * 1.7).min(origin.distance(end) * 0.15);
            }
            let span = end - muzzle;
            let axis = span.normalize_or_zero();
            let side = axis.cross(self.eye).normalize_or_zero();
            let width = self.pixel * if heavy { 2.2 } else { 1.25 } * fade.sqrt();
            let distance = span.length();
            let rise = match shot.kind {
                Mortar => 1.5,
                Artillery => 0.63,
                _ => 0.,
            };
            let reach = match shot.kind {
                Lance => 200.,
                Energy => 62.,
                Flamer => 52.,
                Artillery | Mortar => 45.,
                Cannon => 58.,
                _ => 27.,
            };
            let length = if energy {
                distance
            } else {
                distance.min(reach * self.pixel) * fade
            };
            let tail = end - axis * length;
            if shot.kind == Flamer {
                for i in 0..8 {
                    let t = i as f32 / 7.;
                    let drift = (shot.age * 20. + i as f32 + shot.seed).sin() * t;
                    let p = tail.lerp(end, t) + side * width * drift;
                    let heat = vec3(3.6, 1.28 - t, 0.08) * fade;
                    self.puff(p, width * (1.4 + t * 3.4), heat, drift);
                }
            } else if energy && matches!(shot.flight, Flight::Instant) {
                self.ink.line(tail, end, 1.75 * width, tint);
                self.ink.line(
                    tail + self.eye * 0.002,
                    end + self.eye * 0.002,
                    width * 0.65,
                    self.glow(WHITE),
                );
            } else if !rocket && rise == 0. && matches!(shot.flight, Flight::Instant) {
                self.ink
                    .tri(tail, end + side * width, end - side * width, tint);
            }
            if source_visible && heavy {
                // Flash from the moving barrel, flaring along its bore.
                let bore = (axis + (self.rotation * UP) * rise).normalize_or_zero();
                let nose =
                    muzzle + bore * (radius * if energy { 4. } else { 2.5 }).min(distance * 0.4);
                self.ink.tri(
                    muzzle + side * radius * 0.55,
                    muzzle - side * radius * 0.55,
                    nose,
                    tint,
                );
                if matches!(shot.kind, Cannon | Artillery) {
                    for sign in [-1., 1.] {
                        let jet = muzzle + side * radius * sign * 1.7;
                        self.ink
                            .tri(muzzle, muzzle + axis * radius * 0.72, jet, tint);
                    }
                }
            }
        }
        if source_visible {
            if heavy && !src.unit.airborne && !energy {
                let ground = self.ground((muzzle - self.eye * 1.02).xz());
                air.flash(ground, k * 6., shot.tint(), fade * 0.48);
            }
            self.burst(muzzle, radius, tint, if energy { 4 } else { 6 }, shot.seed);
            if heavy {
                self.burst(
                    muzzle + self.eye * 0.003,
                    radius * 0.62,
                    self.glow(WHITE),
                    5,
                    shot.seed,
                );
            }
        }
    }

    fn impact(&mut self, hit: Impact, p: Vec3, k: f32, t: f32, seed: f32, tint: Vec3) {
        let detail = self.g.metres_per_pixel() < 12.;
        let w = (k * 0.14).max(self.pixel);
        let airborne = hit.unit.is_some_and(|u| u.airborne);
        let lost = hit.outcome == Outcome::Destroyed;
        let scale = if lost { 4.2 } else { 2.3 } * k;
        let flash = (1. - t * if lost { 4. } else { 2.5 }).max(0.);
        if detail {
            // Broken, rising smoke silhouette behind the hot core.
            for i in 0..3 {
                let drift =
                    self.screen_direction(seed + i as f32 / 3.) * 0.42 + (self.rotation * UP);
                let centre = p - self.eye * 0.01 + drift * scale * (0.35 + 1.7 * t);
                let radius = (0.44 + t) * (1. - t) * scale;
                let tint = Vec3::splat(0.044 + 0.028 * i as f32 + 0.07 * t);
                self.puff(centre, radius, tint, seed);
            }
            if !airborne && lost {
                let floor = self.ground(Vec2::from(hit.pos) * self.g.scale()) + self.eye * 1.015;
                if t < 0.42 {
                    self.blast_dust(floor, scale, t / 0.42, seed);
                }
                if hit
                    .unit
                    .is_some_and(|u| !catalog().units[u.kind].can_be_transported)
                {
                    self.fragments(floor, scale, t, seed);
                }
            }
            if lost && t < 0.5 {
                for i in 0..5 {
                    let ray = self.screen_direction(seed + i as f32 / 5.);
                    let centre = p + (ray * (0.36 + 0.6 * t) + (self.rotation * UP) * t) * scale;
                    let tint = self.glow(vec3(3., 0.64, 0.06) * (1. - 2. * t));
                    self.puff(centre, scale * (0.54 - 1.08 * t), tint * 0.72, seed);
                }
            }
        }
        if flash > 0. {
            self.burst(p, scale * flash, self.glow(tint), 7, seed);
            self.burst(
                p + self.eye * 0.005,
                scale * 0.58 * flash,
                self.glow(WHITE),
                5,
                seed,
            );
        }
        if lost && t < 0.65 {
            for i in 0..if detail { 9 } else { 5 } {
                let ray = self.screen_direction(seed + i as f32 * 0.382);
                let centre = p + (ray * (0.52 + t * 2.4) - (self.rotation * UP) * t * t) * scale;
                self.ink.line(
                    centre,
                    centre + ray * scale * 0.35,
                    w * (1. - t),
                    self.glow(FIRE * (0.65 - t)),
                );
            }
        }
    }

    fn blast_dust(&mut self, floor: Vec3, scale: f32, t: f32, seed: f32) {
        let ring = Base::flat(floor, scale);
        let radius = 0.36 + 1.92 * t.sqrt();
        for i in 0..8 {
            let turn = seed + i as f32 * 0.125;
            let (s, c) = (turn * std::f32::consts::TAU).sin_cos();
            let tint = vec3(0.46, 0.34, 0.23) * (1. - 0.66 * t);
            let r = radius * (0.95 + 0.08 * (s * 15.).sin());
            ring.arc(&mut self.ink, r, 0.15 * (1. - t), turn..turn + 0.082, tint);
            let dust = ring.at(s * r, -c * r) + Vec3::Y * scale * t * 0.24;
            self.puff(dust, scale * (0.13 + t * 0.18) * (1. - t), tint, turn);
        }
    }

    fn fragments(&mut self, floor: Vec3, scale: f32, t: f32, seed: f32) {
        // Distinct flight times and spin, but identical trajectories on every
        // redraw of a paused frame. Each chip drops back onto the ground plane.
        for i in 0..8 {
            let n = i as f32;
            let speed = (seed + n * 0.382).fract();
            let phase = t / (0.58 + speed * 0.37);
            if phase >= 1. {
                continue;
            }
            let (s, c) = (seed * std::f32::consts::TAU + n * 2.4).sin_cos();
            let out = vec3(c, 0., s) * phase * (1.4 + speed * 1.5);
            let rise = 4. * phase * (1. - phase) * (0.92 + speed * 0.91);
            let p = floor + (out + Vec3::Y * rise) * scale;
            let r = scale * (0.1 + 0.055 * speed) * ((1. - phase) * 5.).min(1.);
            let edge = self.screen_direction(speed + phase * 1.6) * r * 1.4;
            let corner = edge.cross(self.eye) * 0.65;
            let heat = self.glow(vec3(6., 1.35, 0.14) * (1. - phase * 1.7).max(0.));
            self.ink.tri(p - edge, p + corner, p + edge, INK);
            self.ink.tri(
                p - edge,
                p - corner,
                p + edge,
                heat.max(vec3(0.21, 0.18, 0.16)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feedback::Effect;
    use isle_rules::{CombatEvent, Launch};

    fn volley(slot: usize, outcome: Option<Outcome>, age: f32, reduced: bool) -> Mesh {
        firing("sdf_centurion_mk3", slot, outcome, age, reduced, 1500.)
    }

    fn firing(
        profile: &str,
        slot: usize,
        outcome: Option<Outcome>,
        age: f32,
        reduced: bool,
        width: f32,
    ) -> Mesh {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.reduced_flashes = reduced;
        g.zoom = g.zoom_for_width(width);
        g.focus_point([0., 0.]);
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == profile)
                .unwrap(),
            pos: [-280., 0.],
            airborne: false,
        };
        let event = CombatEvent {
            id: 5,
            tick: 1,
            source: Some(Launch::new(unit, slot)),
            impact: outcome.map(|outcome| Impact {
                pos: [280., 0.],
                unit: None,
                outcome,
            }),
        };
        g.feedback.playback(&[event], 0., true);
        g.feedback.active[0].age = age;
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.combat(&mut default());
        painter.ink.finish(&mut mesh);
        mesh
    }

    #[test]
    fn artillery_has_a_solid_body_and_plasma_has_its_own_profile() {
        let colours = |name| {
            let mesh = firing(name, 0, Some(Outcome::Miss), 0.28, false, 360.);
            let bevy::mesh::VertexAttributeValues::Float32x4(colours) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            colours.clone()
        };
        let shell = colours("sdf_tremor_cannon");
        let mortar = colours("sdf_mortar_team");
        let plasma = colours("vanguard_plasma_mortar");
        assert!(
            shell.iter().filter(|c| c[0] < 1. && c[1] < 1.).count() > 60,
            "missing shaded casing"
        );
        assert_ne!(mortar, shell);
        assert!(plasma.iter().any(|c| c[2] > 1. && c[2] > 2. * c[0]));
        assert_ne!(plasma, mortar);
    }

    #[test]
    fn aircraft_flares_spread_fade_and_respect_reduced_flashes() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(600.);
        g.focus_point([0., 0.]);
        for name in ["sdf_nova_aa", "vanguard_raven_hunter"] {
            g.view.state.flares = vec![isle_rules::FlareBurst {
                origin: [0., 0.],
                kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
                tick: 0,
                heading: 0.,
            }];
            let mut draw = |tick, reduced| {
                g.view.state.tick = tick;
                g.settings.reduced_flashes = reduced;
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
                let mut painter = Painter::begin(&g, &mut mesh);
                painter.combat(&mut default());
                painter.ink.finish(&mut mesh);
                mesh
            };
            let start = draw(0, false);
            let full = draw(24, false);
            assert!(full.count_vertices() > start.count_vertices());
            let dim = draw(24, true);
            let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                dim.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            assert!(colors.iter().all(|c| c[..3].iter().all(|v| *v <= 1.001)));
            assert_eq!(
                draw(isle_rules::FlareBurst::DURATION, false).count_vertices(),
                0
            );
        }
    }

    #[test]
    fn tactical_shells_cross_fog_only_for_our_team() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.view.state.units.clear();
        g.size = vec2(800., 600.);
        g.zoom = 1.;
        g.focus_point([0., 0.]);
        assert!(g.metres_per_pixel() > 50.);
        let team = g.team();
        let mut draw = |profile: &str, owner, spotter: bool, width| {
            g.zoom = g.zoom_for_width(width);
            // At inspection zoom, centre on the projected apex. Both
            // endpoints and the straight line between them are off screen.
            let kind = catalog()
                .units
                .iter()
                .position(|u| u.id == profile)
                .unwrap();
            let shell = ShellKind::from_weapon(&catalog().units[kind].weapons[0].id).unwrap();
            g.focus_point([0., -0.75 * shell.lift(4000.)]);
            g.view.state.units.clear();
            let unit = CombatUnit {
                id: 1,
                owner,
                kind,
                pos: [-2000., 0.],
                airborne: false,
            };
            if spotter {
                g.view.state.units.push(Unit {
                    id: 2,
                    owner: team,
                    team,
                    kind: unit.kind,
                    hp: 10.,
                    pos: [0., 0.],
                    ..default()
                });
            }
            let event = CombatEvent {
                id: 1,
                tick: 1,
                source: Some(Launch::new(unit, 0)),
                impact: Some(Impact {
                    pos: [2000., 0.],
                    unit: None,
                    outcome: Outcome::Miss,
                }),
            };
            g.feedback = default();
            g.feedback.playback(&[event], 0., true);
            g.feedback.active[0].age = shell.travel_seconds(4000.) * 0.5;
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(&g, &mut mesh);
            painter.combat(&mut default());
            painter.ink.finish(&mut mesh);
            mesh.count_vertices()
        };
        for profile in [
            "sdf_tremor_cannon",
            "sdf_mortar_team",
            "vanguard_plasma_mortar",
            "sdf_barrage_launcher",
            "sdf_vortex_missile",
            "vanguard_ion_battery",
        ] {
            for width in [50000., 20000., 1500., 300.] {
                assert!(draw(profile, team, false, width) > 0);
                assert_eq!(draw(profile, 1 - team, false, width), 0);
                assert!(draw(profile, 1 - team, true, width) > 0);
            }
        }
    }

    #[test]
    fn a_gunship_above_the_lower_screen_edge_keeps_its_muzzle_flash() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(104.);
        g.focus_point([-8020., 0.]);
        let unit = CombatUnit {
            id: 8,
            owner: 0,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_falcon_gunship_at")
                .unwrap(),
            pos: [-8020., g.visible_world().max.y / g.scale() + 18.],
            airborne: true,
        };
        let floor = g.project(unit.pos);
        let lift = models::Kind::Lift.altitude() * 0.6 / g.metres_per_pixel();
        assert!(!g.field_rect().contains(floor));
        assert!(g.field_rect().contains(floor - Vec2::Y * lift));
        g.feedback.active.push(Effect {
            flight: Default::default(),
            event: CombatEvent {
                id: 1,
                tick: 1,
                source: Some(Launch::new(unit, 0)),
                impact: None,
            },
            age: 0.02,
        });
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.combat(&mut default());
        painter.ink.finish(&mut mesh);
        assert!(mesh.count_vertices() > 0);
    }

    #[test]
    fn missed_aa_missile_flies_past_then_turns_back_and_crashes_clear_of_the_aircraft() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(380.);
        g.focus_point([-3480., 812.]);
        let unit = |id: u32, kind: &str, x: f32| CombatUnit {
            id,
            owner: (id - 1) as usize,
            airborne: id == 2,
            kind: catalog().units.iter().position(|u| u.id == kind).unwrap(),
            pos: [-3480. + x, 812.],
        };
        let target = unit(2, "vanguard_raven_hunter", 10.);
        let e = CombatEvent {
            id: 313,
            tick: 1,
            source: Some(Launch::new(unit(1, "sdf_cloudguard", -80.), 0)),
            impact: Some(Impact {
                unit: Some(target),
                pos: target.pos,
                outcome: Outcome::Miss,
            }),
        };
        g.feedback.playback(&[e], 0., true);
        let Flight::Missile {
            seconds,
            flyby: Some(flyby),
        } = g.feedback.active[0].flight
        else {
            panic!()
        };
        let mut sample = |after_pass: f32| {
            g.feedback.active[0].age = seconds * (flyby.pass + (1. - flyby.pass) * after_pass);
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(&g, &mut mesh);
            let (pos, _) = painter.contact(target.pos, Some(target));
            painter.combat(&mut default());
            painter.ink.finish(&mut mesh);
            let vertices = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!vertices.is_empty());
            (vertices.iter().map(|&p| Vec3::from(p)).sum::<Vec3>() / vertices.len() as f32 - pos)
                / g.scale()
        };
        let pass = sample(0.);
        let turn = sample(0.45);
        let dive = sample(0.86);
        assert!(pass.z.abs() > 10. && pass.y.abs() < 9., "pass {pass:?}");
        assert!(turn.x > 30. && turn.y > -10., "turn {turn:?}");
        assert!(
            dive.x < turn.x - 12. && dive.z * pass.z < 0. && dive.y < -15.,
            "dive {dive:?}"
        );
    }

    #[test]
    fn a_mortar_drops_steeply_and_a_flame_broadens_into_a_cone() {
        let extent = |profile, slot, age| {
            let mesh = firing(profile, slot, Some(Outcome::Unaffected), age, true, 1500.);
            let points = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let heights = points
                .iter()
                .filter(|p| p[0] > 0.)
                .map(|p| Vec3::from(*p).dot(UP));
            heights.clone().fold(f32::NEG_INFINITY, f32::max)
                - heights.fold(f32::INFINITY, f32::min)
        };
        let tracer = extent("sdf_centurion_mk3", 1, 0.13);
        assert!(tracer > 0.);
        let flame = extent("sdf_engineer", 1, 0.01);
        let shell = extent("sdf_mortar_team", 0, 0.48);
        assert!(flame > tracer * 2.);
        assert!(shell > flame);
    }

    #[test]
    fn the_firing_slot_distinguishes_pulse_cannon_and_rocket_at_tactical_zoom() {
        let colors = |slot| {
            let mesh = volley(slot, Some(Outcome::Unaffected), 0.03, false);
            let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            assert!(!colors.is_empty());
            colors.to_vec()
        };
        let pulse = colors(0);
        assert!(pulse.iter().any(|c| c[2] > c[0] && c[2] > 1.));
        let kinetic = colors(1);
        assert!(kinetic.iter().any(|c| c[0] > c[2] && c[0] > 1.));
        assert_ne!(kinetic, colors(2));
    }

    #[test]
    fn a_hidden_target_never_gets_a_path_and_travelling_rounds_delay_the_contact() {
        let points = |slot, outcome, age| {
            let mesh = volley(slot, outcome, age, false);
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .to_vec()
        };
        for slot in [1, 2] {
            assert!(points(slot, None, 0.03).iter().all(|p| p[0] < 0.));
            assert!(points(slot, None, 0.12).is_empty());
        }
        let hit = Some(Outcome::StructureHit);
        assert!(points(1, hit, 0.).iter().all(|p| p[0] < 0.));
        assert!(points(1, hit, 0.18).iter().any(|p| p[0] > 0.));
        assert!(points(2, hit, 0.).iter().all(|p| p[0] < 0.));
        assert!(points(2, hit, 0.6).iter().any(|p| p[0] > 0.));
    }

    #[test]
    fn the_tracer_and_missile_cross_the_gap_instead_of_staying_at_the_target() {
        for (slot, early, late) in [(1, 0.07, 0.13), (2, 0.18, 0.42)] {
            for (age, side) in [(early, -1.), (late, 1.)] {
                let mesh = volley(slot, Some(Outcome::Unaffected), age, false);
                let points = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                assert!(!points.is_empty());
                assert!(points.iter().flatten().all(|x| x.is_finite()));
                assert!(points.iter().all(|p| p[0] * side > 0.));
            }
        }
    }

    #[test]
    fn a_laser_miss_on_a_unit_renders_the_same_beam_and_sparks_as_a_glance() {
        let render = |id, outcome, age| {
            let mut g = Game::default();
            g.launch(Room::Practice);
            g.view.state.phase = Phase::Playing;
            g.zoom = g.zoom_for_width(220.);
            g.focus_point([0., 0.]);
            let gun = CombatUnit {
                id: 1,
                owner: 0,
                airborne: false,
                pos: [-38., 0.],
                kind: catalog()
                    .units
                    .iter()
                    .position(|u| u.id == "vanguard_hunter_tank_laser")
                    .unwrap(),
            };
            let target = CombatUnit {
                id: 2,
                owner: 1,
                pos: [38., 0.],
                ..gun
            };
            let event = CombatEvent {
                id,
                tick: 1,
                source: Some(Launch::new(gun, 0)),
                impact: Some(Impact {
                    pos: target.pos,
                    unit: Some(target),
                    outcome,
                }),
            };
            g.feedback.playback(&[event], 0., true);
            let fx = &mut g.feedback.active[0];
            assert_eq!(fx.event, event);
            fx.age = age;
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(&g, &mut mesh);
            painter.combat(&mut default());
            painter.ink.finish(&mut mesh);
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .map(|p| (Vec3::from(*p) - OVERLAY * 1.02) / g.scale())
                .collect::<Vec<_>>()
        };
        for id in [133, 163] {
            for age in [0., 0.16, 0.38] {
                let glance = render(id, Outcome::Glance, age);
                assert!(!glance.is_empty());
                assert!(render(id, Outcome::Miss, age) == glance);
            }
        }
        let sky = render(133, Outcome::Miss, 0.);
        assert!(
            sky.iter().any(|v| v.x > 70. && v.y > 50.),
            "beam stopped at the hull"
        );
        let ground = render(163, Outcome::Miss, 0.);
        let g = Game::default();
        assert!(
            ground
                .iter()
                .any(|v| v.x > 48. && (v.y - g.map().height(v.xz().to_array())).abs() < 0.1)
        );
    }

    #[test]
    fn missile_dust_outlasts_small_arms_and_clears_without_a_wreck() {
        let at = |slot, age| volley(slot, Some(Outcome::Miss), age, false).count_vertices();
        assert_eq!(at(1, 0.68), 0);
        assert!(at(2, 1.08) > 0);
        assert_eq!(at(2, 1.45), 0);
    }

    #[test]
    fn reduced_flashes_caps_each_firing_slot_and_all_hot_debris() {
        for slot in 0..3 {
            for age in [0., 0.04, 0.1, 0.35, 0.65] {
                let mesh = volley(slot, Some(Outcome::Destroyed), age, true);
                let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                    mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
                else {
                    panic!()
                };
                assert!(colors.iter().flatten().all(|c| (0.0..=1.).contains(c)));
            }
        }
    }

    fn paint(outcome: Outcome, hidden: bool, reduced: bool, age: f32) -> (usize, f32) {
        let mut g = Game {
            room: Room::Practice,
            ..Default::default()
        };
        g.view.connected = true;
        g.settings.reduced_flashes = reduced;
        g.zoom = g.zoom_for_width(650.);
        g.focus_point([0., 0.]);
        let target = CombatUnit {
            id: 4,
            owner: 0,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            pos: [0., 0.],
            airborne: false,
        };
        let gun = Launch {
            stage: Default::default(),
            unit: CombatUnit {
                pos: [-180., 0.],
                owner: 1,
                id: 6,
                ..target
            },
            slot: 0,
        };
        let event = CombatEvent {
            tick: 1,
            id: 1,
            source: (!hidden).then_some(gun),
            impact: Some(Impact {
                unit: Some(target),
                pos: target.pos,
                outcome,
            }),
        };
        g.feedback.playback(&[event], 0., true);
        g.feedback.active[0].age = age;
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.combat(&mut default());
        painter.ink.finish(&mut mesh);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(positions.iter().flatten().all(|x| x.is_finite()));
        if hidden {
            assert!(positions.iter().all(|v| v[0].abs() < 32. * g.scale()));
        }
        let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            panic!()
        };
        (
            positions.len(),
            colors.iter().flatten().copied().fold(0., f32::max),
        )
    }

    #[test]
    fn metal_fragments_keep_falling_after_the_sparks_have_cooled() {
        let late = paint(Outcome::Destroyed, true, false, 0.63);
        let clearing = paint(Outcome::Destroyed, true, false, 0.87);
        assert!(late.0 > clearing.0);
        assert!(late.1 <= 1.);
    }

    #[test]
    fn a_miss_kicks_up_dust_and_only_a_confirmed_hit_flashes() {
        assert_eq!(paint(Outcome::Unaffected, true, false, 0.).0, 0);
        let miss = paint(Outcome::Miss, true, false, 0.);
        assert!(miss.0 > 0 && miss.1 <= 1.);
        let hit = paint(Outcome::Penetration, true, false, 0.);
        assert!(hit.1 > 1.);
        assert!(paint(Outcome::Penetration, false, false, 0.14).1 > 1.);
        assert!(paint(Outcome::Penetration, false, true, 0.).1 <= 1.);
        assert_ne!(paint(Outcome::Glance, true, false, 0.).0, hit.0);
        assert!(paint(Outcome::Destroyed, true, false, 0.6).0 > 0);
    }

    fn sighting_pixels(kind: ShellKind, width: f32, yaw: f32, direction: Vec3) -> Vec<Vec3> {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.yaw = yaw;
        g.zoom = g.zoom_for_width(width);
        g.view.state.shells.push(isle_rules::ShellTrace {
            kind,
            position: [0., 180., 0.],
            direction: direction.into(),
        });
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.combat(&mut default());
        let center = Vec3::Y * (180. * g.scale()) + painter.eye * 1.02;
        let pixel = painter.pixel;
        painter.ink.finish(&mut mesh);
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .map(|&p| (Vec3::from(p) - center) / pixel)
            .collect()
    }

    #[test]
    fn tactical_shell_fits_inside_a_unit_marker() {
        let points = sighting_pixels(ShellKind::Howitzer, 12000., 0., Vec3::X);
        let radius = points.iter().map(|p| p.length()).fold(0., f32::max);
        assert!((5.0..=7.0).contains(&radius), "shell radius {radius} px");
    }

    #[test]
    fn all_artillery_icons_stay_compact_and_switch_to_solid_models_up_close() {
        for kind in [
            ShellKind::Howitzer,
            ShellKind::Mortar,
            ShellKind::Rocket,
            ShellKind::Missile,
            ShellKind::Plasma,
            ShellKind::Ion,
        ] {
            let direction = vec3(1., -0.65, 0.25).normalize();
            for (width, yaw) in [(50000., 0.), (8000., 0.7), (2600., -1.3)] {
                let points = sighting_pixels(kind, width, yaw, direction);
                let eye = Quat::from_rotation_y(yaw) * OVERLAY;
                let radius = points
                    .iter()
                    .map(|p| p.reject_from_normalized(eye).length())
                    .fold(0., f32::max);
                assert!(
                    (radius - 6.5).abs() < 0.01,
                    "{kind:?} at {width} m spans {radius} px"
                );
                assert!(points.len() <= 80 && points.iter().all(|p| p.is_finite()));
            }
            let detail = sighting_pixels(kind, 150., 0., direction);
            assert!(
                detail.len() > 100 && detail.iter().any(|p| p.dot(OVERLAY).abs() > 1.),
                "{kind:?} needs a solid body"
            );
        }
    }

    #[test]
    fn icon_nose_follows_the_projected_flight_after_rotating_the_map() {
        let yaw = 0.82;
        let eye = Quat::from_rotation_y(yaw) * OVERLAY;
        let axis = vec3(1., -0.5, 0.3).normalize();
        let tip = axis.reject_from_normalized(eye).normalize() * 5.;
        let points = sighting_pixels(ShellKind::Howitzer, 8000., yaw, axis);
        assert!(points.iter().any(|p| p.distance(tip) < 0.01));
    }
}
