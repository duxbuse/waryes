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

pub(super) fn dust_colour(map: usize) -> Vec3 {
    match map {
        3 => vec3(0.73, 0.79, 0.86),
        2 => vec3(0.63, 0.32, 0.13),
        _ => vec3(0.41, 0.28, 0.17),
    }
}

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
            let fold = (angle * 7.71 + seed).fract().abs();
            let b = p + self.screen_direction(angle + step * (0.26 + 0.35 * fold))
                * (radius * (0.42 + 0.69 * fold));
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
            // A transport may already be descending when struck. Use the
            // kill event's recorded height for culling, the missile tip and
            // the flash. Earlier shots from the same aircraft stay put.
            let drop = if let Some(unit) = impact
                .filter(|hit| hit.outcome == Outcome::Destroyed)
                .and_then(|hit| hit.unit)
                .filter(|u| u.airborne)
            {
                let cruise = models::classify(&catalog().units[unit.kind]).altitude();
                self.g
                    .feedback
                    .burns
                    .iter()
                    .find(|b| b.id == e.id)
                    .and_then(|b| b.fall)
                    .map_or(0., |fall| (cruise - fall.height) * scale)
            } else {
                0.
            };
            let target = impact.map(|i| projected(i.pos, i.unit) + depth * (0.75 * drop));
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
                    tracers > 0
                        && effect.impact_age()
                            < 0.1 + (tracers - 1) as f32 * crate::feedback::TRACER_INTERVAL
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
            let strike = impact.map(|hit| {
                let mut point = Strike::new(self, hit, shot.as_ref(), seed);
                point.pos.y -= drop;
                point
            });
            let exposure = match &shot {
                Some(s) if s.kind == Sound::Flamer => projectiles::FLAME_DURATION,
                Some(s) if catalog().units[s.launch.unit.kind].id == "sdf_orbital_lance_strike" => {
                    0.41
                }
                _ => 0.115,
            };
            if let Some(s) = &shot
                && (travelling || age < exposure && (s.kind.heavy() || !overview))
            {
                let end = strike
                    .filter(|_| travelling || !overview && hit_visible)
                    .map(|point| point.pos);
                if travelling && let Some(end) = end {
                    self.projectile(e.id, s, end, air);
                }
                if age < exposure && s.launch.stage != isle_rules::ShotStage::Landed {
                    if source_visible
                        && !s.launch.unit.airborne
                        && matches!(
                            s.kind,
                            Sound::Cannon
                                | Sound::Artillery
                                | Sound::Launcher
                                | Sound::Missile
                                | Sound::Mortar
                        )
                        && let Some(&Muzzle { tip, forward }) =
                            self.muzzles.get(&(s.launch.unit.id, s.launch.slot))
                    {
                        let model = models::classify(&catalog().units[s.launch.unit.kind]);
                        let tip = (tip - self.eye * 1.02).xz();
                        let origin = Vec2::from(s.launch.unit.pos) * scale;
                        // An artillery discharge reports no target. A cell's lateral
                        // offset is independent of the animated rack's azimuth.
                        let axis = match (s.kind, impact) {
                            (Sound::Launcher | Sound::Missile, Some(hit)) => {
                                Vec2::from(hit.pos) * scale - origin
                            }
                            (Sound::Launcher | Sound::Missile, None) if forward != Vec2::ZERO => {
                                forward
                            }
                            _ => tip - origin,
                        };
                        air.muzzle_pressure(
                            e.id,
                            tip,
                            axis,
                            model.metres().min(6.) * scale,
                            age,
                            s.kind,
                        );
                    }
                    self.fire(s, end, source_visible, air);
                }
            }
            if let (Some(hit), Some(point)) = (impact, strike) {
                if !hit_visible
                    || overview
                        && !matches!(
                            hit.outcome,
                            Outcome::Destroyed | Outcome::Detonation { .. } | Outcome::Crash { .. }
                        )
                {
                    continue;
                }
                let t = effect.impact_age() / effect.impact_duration();
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                match hit.outcome {
                    Outcome::Detonation { radius, .. } | Outcome::Crash { radius } => {
                        let tint = match hit.outcome {
                            Outcome::Detonation {
                                kind: ShellKind::Plasma,
                                ..
                            } => PLASMA,
                            Outcome::Detonation {
                                kind: ShellKind::Ion,
                                ..
                            } => vec3(2.6, 0.8, 8.),
                            _ => FIRE,
                        };
                        let ground = self.ground(Vec2::from(hit.pos) * scale);
                        let metres = f32::from(radius);
                        // At map scale keep the charge readable without drawing a
                        // second tactical range ring over the real blast footprint.
                        let width = if matches!(hit.outcome, Outcome::Crash { .. }) {
                            0.56
                        } else {
                            0.34
                        };
                        let size =
                            (metres * width * scale).max(self.pixel * (4.8 + metres * 0.085));
                        let centre = ground + self.eye * 1.02;
                        air.flash(
                            ground,
                            metres * scale,
                            tint,
                            0.35 * (1. - 9. * t).max(0.).powi(2),
                        );
                        self.impact(hit, (centre, size), t, seed, tint, air);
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
                self.impact(hit, (p, k), t, seed, tint, air);
            }
        }
    }

    fn muzzle(&self, launch: Launch) -> Option<Vec3> {
        self.muzzles
            .get(&(launch.unit.id, launch.slot))
            .map(|m| m.tip)
    }

    // Beams and jets need both observed endpoints. Moving rounds draw
    // their own path and share only the muzzle flash.
    fn fire(
        &mut self,
        shot: &Shot,
        end: Option<Vec3>,
        source_visible: bool,
        air: &mut atmosphere::Air,
    ) {
        use Sound::*;
        let src = shot.launch;
        // The uplink is a designator. The visible energy arrives above the
        // confirmed impact, without drawing a line back to the observer.
        if catalog().units[src.unit.kind].id == "sdf_orbital_lance_strike" {
            if let Some(point) = end {
                // A rapidly cooling core leaves a brief contracting corona
                // only where the strike is already visible to this player.
                let t = (shot.age / 0.41).clamp(0., 1.);
                let fade = (1. - t).powi(2);
                for i in 0..6 {
                    let (z, x) = (i as f32 * std::f32::consts::TAU / 6. + t * 0.75).sin_cos();
                    let radial = vec3(x, 0., z) * self.pixel * (9. + 17. * t);
                    self.ink.line(
                        point + radial,
                        point + radial * 1.42,
                        self.pixel * fade * 2.,
                        self.glow(PLASMA * fade),
                    );
                }
                let top = point + Vec3::Y * 184. * self.g.scale();
                let width = self.pixel * fade.sqrt() / (1. + 4. * t);
                self.ink
                    .line(top, point, width * 9., self.glow(PLASMA * fade));
                self.ink.line(
                    top + self.eye * 0.004,
                    point + self.eye * 0.004,
                    width * 3.,
                    self.glow(WHITE * fade),
                );
                self.burst(point, 18. * width, self.glow(PLASMA * fade), 9, shot.seed);
            }
            return;
        }
        let heavy = shot.kind.heavy();
        let energy = matches!(shot.kind, Energy | Lance);
        let rocket = matches!(shot.kind, Launcher | Missile);
        let (origin, k) = self.contact(src.unit.pos, Some(src.unit));
        let mut muzzle = self.muzzle(src).unwrap_or(origin);
        if shot.kind == Flamer
            && let Some(end) = end
        {
            if source_visible {
                let heat = (1. - shot.age / projectiles::FLAME_DURATION).max(0.);
                air.spill(
                    muzzle - self.eye * 1.02,
                    6. * self.g.scale(),
                    FIRE,
                    0.34 * heat,
                );
            }
            self.flame_stream(shot, muzzle, end, air);
            return;
        }
        let life = if rocket {
            0.115
        } else if heavy {
            0.098
        } else {
            0.065
        };
        let fade = 1. - shot.age / life;
        if matches!(shot.kind, Melee | Bomb) {
            return;
        }
        // The source of light stays on the real gun, clear of the camera
        // bias used for opaque tracers and of their synthetic launch offset.
        if source_visible && (heavy || energy) {
            let at = muzzle - self.eye * 1.02;
            let reach = if heavy { 5.6 } else { 2.6 };
            let range = (k * reach).min(24. * self.g.scale());
            let power = if heavy { 1. } else { 0.23 };
            let pulse = power * (1. - shot.age / 0.115).max(0.);
            air.spill(at, range, shot.tint(), pulse);
            if heavy && !src.unit.airborne {
                air.flash(self.ground(at.xz()), range, shot.tint(), pulse * 0.18);
            }
        }
        if fade <= 0. {
            return;
        }
        let tint = self.glow(shot.tint());
        // Limit close-up muzzle bloom so the barrel and first few metres of
        // the round remain visible even on the narrowest inspection camera.
        // The longest jet reaches 2.5 radii from the muzzle. Keep its
        // bright core on the barrel even with a crew vehicle just ahead.
        let radius_limit = if heavy && !src.unit.airborne {
            let side = self.g.state().side(src.unit.owner);
            let gap = clearance(&self.hulls, self.eye, src.unit.id, side, muzzle);
            (0.4 * gap).max(4. * self.pixel)
        } else {
            f32::INFINITY
        };
        let radius = (k * if heavy { 2.8 } else { 1.4 })
            .min(self.pixel * if heavy { 29. } else { 14. })
            .min(radius_limit);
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
            if energy && matches!(shot.flight, Flight::Instant) {
                self.ink.line(muzzle, end, 1.75 * width, tint);
                self.ink.line(
                    muzzle + self.eye * 0.002,
                    end + self.eye * 0.002,
                    width * 0.65,
                    self.glow(WHITE),
                );
            } else if !rocket
                && !matches!(shot.kind, Mortar | Artillery)
                && matches!(shot.flight, Flight::Instant)
            {
                let reach = if shot.kind == Cannon { 58. } else { 27. };
                let tail = end - axis * distance.min(reach * self.pixel) * fade;
                self.ink
                    .tri(tail, end + side * width, end - side * width, tint);
            }
        }
        if source_visible {
            if let Some(end) = end
                && !rocket
            {
                self.discharge(shot, muzzle, end, radius, fade, air);
            } else {
                // No directional geometry from a partial contact. Rockets
                // light the tube briefly before the exhaust takes over.
                self.puff(muzzle, radius * 0.58 * fade, tint, shot.seed);
            }
        }
    }

    fn impact(
        &mut self,
        hit: Impact,
        (p, k): (Vec3, f32),
        t: f32,
        seed: f32,
        tint: Vec3,
        air: &mut atmosphere::Air,
    ) {
        let metre = self.g.scale();
        let lost = hit.outcome == Outcome::Destroyed;
        let crash = matches!(hit.outcome, Outcome::Crash { .. });
        let shell = crash || matches!(hit.outcome, Outcome::Detonation { .. });
        let airborne = hit.unit.is_some_and(|u| u.airborne);
        let material = if shell && !self.g.map().ground(hit.pos) {
            Ejecta::Water
        } else if hit.unit.is_none() && !shell {
            Ejecta::Masonry
        } else if crash
            || lost
                && hit
                    .unit
                    .is_some_and(|u| !models::classify(&catalog().units[u.kind]).squad())
        {
            Ejecta::Metal
        } else {
            Ejecta::Soil
        };
        let blast = shell || material == Ejecta::Metal;
        let radius = if shell {
            k
        } else if blast {
            (k * 3.35).min((metre * 27.).max(self.pixel * 7.))
        } else {
            // The hit is local to the plate. A penetration on a carrier
            // should not bloom to cover the whole chassis.
            (k * 1.45).min((metre * 4.5).max(self.pixel * 3.))
        };
        let site = if let Some(u) = hit
            .unit
            .filter(|u| lost && catalog().units[u.kind].category == "RAIL")
        {
            freight::engine_anchor(
                self.g,
                u.owner,
                hit.pos,
                t * crate::feedback::GROUND_LOSS_DURATION,
            )
        } else {
            Vec2::from(hit.pos)
        };
        let floor = self.ground(site * metre);
        let centre = if site != Vec2::from(hit.pos) {
            p + floor - self.ground(Vec2::from(hit.pos) * metre)
        } else {
            p
        };
        // One light at the seat of the fireball. Secondary lobes share
        // its falloff. The airborne flash follows the recorded altitude.
        if blast {
            let range = (radius * 2.9).min(50. * metre);
            let at = if airborne {
                centre - self.eye * 1.02
            } else {
                floor + Vec3::Y * (range * 0.22)
            };
            let duration = if shell {
                0.28
            } else if airborne {
                0.23
            } else {
                0.40
            };
            air.spill(at, range, tint, (1. - t / duration).max(0.).powi(2));
        } else if material != Ejecta::Masonry {
            air.spill(
                centre - self.eye * 1.02,
                radius * 2.4,
                tint,
                0.32 * (1. - 2.8 * t).max(0.),
            );
        }
        // A shell already leaves a pool of light at its point of impact.
        if !airborne && !shell && material != Ejecta::Masonry {
            let energy = if blast { 0.31 } else { 0.15 };
            air.flash(floor, radius * 2.6, tint, (1. - t * 6.).max(0.) * energy);
        }

        if lost && material == Ejecta::Masonry {
            self.collapse_dust(
                hit.pos,
                t * crate::feedback::GROUND_LOSS_DURATION,
                seed,
                air,
            );
        }
        let detail = radius > 10. * self.pixel && self.metres_per_pixel < 3.5;
        let cool = if airborne && lost {
            0.22
        } else if shell {
            0.29
        } else {
            0.42
        };
        let heat = (1. - t / cool).max(0.);
        if detail {
            if blast && (material != Ejecta::Water || crash) {
                let roll = (seed
                    + 0.127
                        * hit.unit.map_or(8., |unit| {
                            models::classify(&catalog().units[unit.kind]).metres()
                        }))
                .fract();
                self.fireball(centre, radius, t, roll, tint, air);
                if shell && material == Ejecta::Soil {
                    self.earth_column(centre, radius, t, roll, air);
                } else if !airborne && radius > 21. * metre && (0.16..0.89).contains(&t) {
                    // Secondary ignition vents from a separate compartment.
                    let (s, c) = (roll * std::f32::consts::TAU).sin_cos();
                    let offset = vec3(c, 0.27, -s) * radius * 0.46;
                    self.fireball(
                        centre - offset,
                        radius * 0.61,
                        (t - 0.16) / 0.73,
                        1. - roll,
                        tint,
                        air,
                    );
                }
            } else {
                air.impact_smoke(centre - self.eye * 0.01, self.rotation, radius, t, seed);
            }
            if !airborne && material != Ejecta::Masonry && (shell || lost) {
                self.blast_dust(floor + self.eye * 1.015, radius, t, seed, material, air);
            }
            if blast {
                // Carried fragments follow the same filtered path as the
                // wreck. Detached debris in an isolated flash just drops.
                let mut debris = centre;
                if let Some(unit) = hit.unit.filter(|u| u.airborne) {
                    if let Some((fall, age)) = self
                        .g
                        .feedback
                        .burns
                        .iter()
                        .find_map(|b| b.fall.filter(|f| f.id == unit.id).map(|f| (f, b.age)))
                    {
                        let Some(point) = wrecks::airframe(self.g, fall, age) else {
                            return;
                        };
                        debris = point + self.eye * 1.02 + Vec3::Y * k;
                    } else {
                        let age = t * crate::feedback::AIR_LOSS_DURATION;
                        debris.y -= (6. + 4.905 * age) * age * metre;
                    }
                }
                self.fragments(debris, radius, t, seed, material, airborne);
            }
        }
        if heat > 0. || blast && t < 0.59 {
            let quiet = self.g.settings.reduced_flashes;
            let hot = match material {
                Ejecta::Masonry => vec3(0.54, 0.46, 0.33),
                Ejecta::Water => vec3(0.69, 0.82, 0.91),
                _ if quiet => self.glow(tint) * 0.72,
                _ => tint,
            };
            let core = if quiet || material == Ejecta::Masonry {
                hot
            } else {
                WHITE
            };
            self.impact_sparks(
                (centre, radius),
                (hot, core),
                t,
                heat,
                seed,
                (detail, blast),
            );
        }
    }

    fn collapse_dust(&self, pos: Point, age: f32, seed: f32, air: &mut atmosphere::Air) {
        let metre = self.g.scale();
        if self.metres_per_pixel < 3.5
            && let Some((half, axis)) = earthworks::footprint(self.g, pos)
        {
            // Sample the ground at each bank. Dust on the back side of
            // the building should be hidden by the walls still standing.
            for bank in 0..16 {
                if let Some((offset, width, opacity)) = collapse_bank(half, bank, age, seed) {
                    let ground = self.ground((Vec2::from(pos) + axis.rotate(offset)) * metre);
                    let r = width * metre;
                    let colour = vec3(0.42, 0.37, 0.31);
                    let roll = seed * std::f32::consts::TAU + bank as f32 * 2.4;
                    // Let the translucent edge meet the soil. Cutting through
                    // the dense centre leaves a straight seam on flat ground.
                    air.billow(
                        ground + Vec3::Y * (r * 0.60),
                        r,
                        colour,
                        opacity,
                        Some(roll),
                    );
                }
            }
        }
    }

    // Use only the recorded contact as a centre. Shots from the fog
    // produce the same short spray, with no inferred incoming bearing.
    fn impact_sparks(
        &mut self,
        (centre, radius): (Vec3, f32),
        (hot, core): (Vec3, Vec3),
        t: f32,
        heat: f32,
        seed: f32,
        (detail, blast): (bool, bool),
    ) {
        let count = if !detail {
            6
        } else if blast {
            24
        } else {
            10
        };
        let reach = if detail { 1.95 } else { 1.05 };
        for i in 0..count {
            let f = i as f32;
            let strength = (seed * 4.73 + f * 0.618).fract();
            let u = t / (0.34 + strength * 0.25);
            if u >= 1. {
                continue;
            }
            let angle = seed + f * 0.463 + strength * 0.18;
            let (s, c) = (angle * std::f32::consts::TAU).sin_cos();
            let ray = vec3(c, 0., s);
            let rise = (seed + f * 0.41).fract();
            let arc = |x: f32| {
                let lift = 4. * x * (1. - x) * (0.13 + 0.88 * rise);
                centre + (ray * ((0.08 + x) * (0.35 + strength) * reach) + Vec3::Y * lift) * radius
            };
            let head = arc((u + 0.065).min(1.));
            let tail = arc((u - 0.035 * (1. - u)).max(0.));
            let energy = (heat * (1. + strength)).min(1.);
            let colour = vec3(0.19, 0.11, 0.066).lerp(hot.lerp(core, rise * heat), energy);
            let width = (self.pixel * 1.7).max(radius * 0.024) * (1. - u) * (0.55 + rise);
            let edge = (head - tail).cross(self.eye).normalize_or_zero() * width;
            self.ink
                .tri(tail, head - edge * 0.57, head + edge * 0.57, colour);
        }
        // Retain a compact, broken core in the opaque batch. It is the
        // fallback when zoom, Low quality, or the soft-particle cap
        // removes the surrounding gas.
        if heat > 0. {
            let span = radius * heat * if detail { 0.135 * heat } else { 0.71 };
            for i in 0..5 {
                let a = seed + i as f32 * 0.382;
                let ray = self.screen_direction(a);
                let r = span * (0.32 + 0.35 * (a * 3.7).fract());
                let pos = centre + (ray * 0.43 + Vec3::Y * t) * span + self.eye * (0.004 * a);
                self.puff(pos, r, hot.lerp(core, (a * 2.7).fract()) * heat, a);
            }
        }
    }

    // The initial impulse spreads rapidly. Compartments ignite at different
    // times, then roll up through the soot and travel with the wind. The
    // cooler outer layer surrounds each pocket of burning gas.
    fn fireball(
        &self,
        p: Vec3,
        radius: f32,
        t: f32,
        seed: f32,
        tint: Vec3,
        air: &mut atmosphere::Air,
    ) {
        let wind = vec3(0.54, 0., 0.84);
        let energy = tint.z > tint.x;
        let quiet = self.g.settings.reduced_flashes;
        let flame = if energy {
            tint * 0.62
        } else {
            vec3(4.6, 0.48, 0.038)
        };
        let core = if energy {
            WHITE.lerp(tint, 0.38)
        } else {
            vec3(8., 2.8, 0.47)
        };
        let soot = if energy {
            vec3(0.046, 0.08, 0.12)
        } else {
            vec3(0.032, 0.024, 0.022)
        };
        let hot = |colour| {
            if quiet {
                self.glow(colour) * 0.72
            } else {
                colour
            }
        };
        // The short incandescent centre occludes the newly excavated
        // ground while the cooler outer material is still accelerating.
        if t < 0.16 {
            let flash = 1. - t / 0.16;
            air.billow(
                p,
                radius * (0.70 + t),
                hot(core),
                0.90 * flash,
                Some(6. * seed + t),
            );
        }
        let rise = 1. - (1. - t).powi(3);
        let fade = (1. - t).powf(1.4);
        for i in 0..9 {
            let f = i as f32;
            let n = (seed * 1.71 + f * 0.618).fract();
            let phase = (seed * 9.3 + f * 0.373).fract();
            let u = (t - phase * 0.055).max(0.);
            let turn = (seed + f * 0.382) * std::f32::consts::TAU + u * (n - 0.5) * 2.6;
            let (s, c) = turn.sin_cos();
            let out = (0.09 + 0.64 * rise.sqrt()) * (0.56 + phase);
            let y = (0.15 + n * 1.48) * (0.22 * rise + t);
            let offset = vec3(c * out, y, s * out) + wind * (t * t * 1.3);
            let at = p + offset * radius;
            let r = radius * (0.28 + phase * 0.24 + rise * (0.27 + n * 0.36));
            let heat = (1. - u / (0.16 + n * 0.23)).max(0.);
            let ash = soot + vec3(0.19, 0.17, 0.14) * (0.23 * n + 0.72 * t);
            air.billow(
                at,
                r * 1.35,
                ash.lerp(hot(flame), 0.14 * heat * heat),
                fade * 0.88,
                Some(turn + t * (n - 0.55) * 4.),
            );
            if heat > 0. {
                let curl = vec3(-s, 0.55, c) * r * (0.15 + 0.32 * rise);
                let light = flame.lerp(core, heat * heat);
                air.billow(
                    at + curl,
                    r * (0.51 + 0.42 * heat),
                    hot(light),
                    heat * 0.87,
                    Some(-turn + t * 3.6),
                );
            }
        }
    }

    // A charge in soil drives a steep fan of clods behind the luminous
    // front. The tips decelerate, leaving denser material at the base.
    fn earth_column(&self, p: Vec3, r: f32, t: f32, seed: f32, air: &mut atmosphere::Air) {
        for i in 0..7 {
            let n = i as f32;
            let speed = (seed * 3.1 + n * 0.618).fract();
            let u = t / (0.55 + speed * 0.45);
            if u >= 1. {
                continue;
            }
            let a = (n * 0.382 + seed) * std::f32::consts::TAU;
            let axis = vec3(a.cos(), 0., a.sin());
            let height = u * (1. - u) * (2.4 + 6.5 * speed);
            let spread = (0.4 + (seed + 7.6 * speed).fract()) * u.sqrt() * 1.6;
            for j in 0..3 {
                let f = 0.44 + j as f32 * 0.28;
                let at = p + (axis * spread + Vec3::Y * height) * f * r;
                let size = r * (0.46 - f * 0.29 + 0.41 * u);
                let tint = vec3(0.19, 0.13, 0.086) * (0.67 + 0.44 * speed + 0.98 * u);
                air.billow(
                    at,
                    size,
                    tint,
                    (u * 13.).min(1.) * (1. - u).powi(2),
                    Some(a + f * 2.6 + 1.5 * u),
                );
            }
        }
    }

    fn blast_dust(
        &mut self,
        floor: Vec3,
        radius: f32,
        t: f32,
        seed: f32,
        material: Ejecta,
        air: &mut atmosphere::Air,
    ) {
        let water = material == Ejecta::Water;
        let dust = match material {
            Ejecta::Water => vec3(0.66, 0.86, 0.98),
            Ejecta::Masonry => vec3(0.42, 0.37, 0.31),
            _ => dust_colour(self.g.map_id()),
        };
        // Break the pressure front up into dust banks, with separate
        // velocities for slow dense clumps and the thin leading edge.
        let reach = if water { 1.25 } else { 2.5 };
        for i in 0..12 {
            let n = i as f32;
            let lift = (seed * 6.63 + n * 0.7549).fract();
            let speed = (seed + n * 0.618).fract();
            let u = t / (0.55 + lift * 0.45);
            if u >= 1. {
                continue;
            }
            let (s, c) = ((seed + n * 0.382 + lift * 0.053) * std::f32::consts::TAU).sin_cos();
            let spread = reach * (0.09 + u.sqrt()) * (0.44 + speed * 0.68);
            let y = if water {
                6. * u * (1. - u)
            } else {
                u * (0.15 + lift * 0.66)
            };
            let p = floor + vec3(c * spread, y, s * spread) * radius;
            let r = radius * (0.17 + speed * 0.23 + u * 0.59);
            air.billow(
                p,
                r * 1.14,
                dust * (0.56 + lift * 0.66),
                0.78 * (1. - u),
                Some(n * 2.4 + lift + u * 1.13),
            );
        }
    }

    fn fragments(
        &mut self,
        p: Vec3,
        radius: f32,
        t: f32,
        seed: f32,
        material: Ejecta,
        airborne: bool,
    ) {
        let metal = material == Ejecta::Metal;
        let spray = material == Ejecta::Water;
        for i in 0..if metal { 13 } else { 24 } {
            let n = i as f32;
            let speed = (seed + n * 0.382).fract();
            let shape = (seed * 8.73 + n * 0.7549).fract();
            let phase = t / (0.56 + speed * 0.43);
            if phase >= 1. {
                continue;
            }
            let angle = seed * std::f32::consts::TAU + n * 2.4 + shape * 0.85;
            let (s, c) = angle.sin_cos();
            let radial = vec3(c, 0., s);
            let drift = (0.48 + speed * 1.65) * phase * (1.23 - 0.23 * phase);
            let rise = if airborne {
                (shape - 0.42) * t
            } else {
                4. * phase * (1. - phase) * (0.14 + shape * if spray { 1.65 } else { 0.75 })
            };
            let centre = p + radius * (radial * drift + Vec3::Y * rise);
            let size = if metal {
                0.021 + shape * shape * 0.054
            } else {
                0.009 + shape * shape * 0.023
            };
            let r = radius * size * ((1. - phase) * 5.).min(1.);
            let (sin, cos) = (angle + phase * (7. + speed * 16.)).sin_cos();
            let edge = (radial * cos + Vec3::Y * sin) * r;
            let cross = radial.cross(Vec3::Y) * r * (0.28 + shape * 0.63);
            let tip = centre + edge;
            let base = centre - edge * 0.81;
            let highlight = if spray {
                vec3(0.79, 0.92, 1.)
            } else if metal {
                let heat = (1. - phase * 3.).max(0.);
                self.glow(FIRE * heat * heat).max(vec3(0.11, 0.12, 0.14))
            } else {
                vec3(0.22, 0.14, 0.082)
            };
            self.ink
                .tri(tip, base, centre - cross, highlight * (0.67 + 0.3 * sin));
            self.ink.tri(tip, base, centre + cross, highlight * 0.29);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ejecta {
    Soil,
    Water,
    Metal,
    Masonry,
}

// The pressure of a collapsing roof vents through the four walls. Stagger
// the banks and slow their outward travel as they approach the street.
fn collapse_bank(half: Vec2, bank: usize, age: f32, seed: f32) -> Option<(Vec2, f32, f32)> {
    let jitter = (seed * 3.7 + bank as f32 * 0.618).fract();
    let start = 0.24 + jitter * 0.09;
    let u = (age - start) / (0.86 - start);
    if !(0.0..1.).contains(&u) {
        return None;
    }
    let along = (bank % 4) as f32 * 0.5 - 0.75 + 0.24 * (jitter - 0.5);
    let sign = if bank % 8 < 4 { -1. } else { 1. };
    let span = half.max_element().clamp(3., 32.);
    let drift = span * (0.12 + 0.2 * jitter) * u * (2. - u);
    let offset = if bank < 8 {
        vec2((half.x + drift) * sign, half.y * along)
    } else {
        vec2(half.x * along, (half.y + drift) * sign)
    };
    let radius = span * (0.16 + u * 0.32 + jitter * 0.09);
    let opacity = (u * 8.).min(1.) * (1. - u * u) * 0.83;
    Some((offset, radius, opacity))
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
    fn a_ground_detonation_has_one_short_light_even_without_a_visible_gun() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(160.);
        g.focus_point([-3480., 812.]);
        g.feedback.active.push(Effect {
            event: CombatEvent {
                id: 1,
                tick: 1,
                source: None,
                impact: Some(Impact {
                    pos: [-3480., 812.],
                    unit: None,
                    outcome: Outcome::Detonation {
                        kind: ShellKind::Howitzer,
                        radius: 40,
                    },
                }),
            },
            flight: Flight::Instant,
            age: 0.,
        });
        let mut air = atmosphere::Air::default();
        for (age, reduced, expected) in [
            (0., false, 1),
            (0.15, false, 1),
            (0.48, false, 0),
            (0., true, 0),
        ] {
            g.feedback.active[0].age = age;
            g.settings.reduced_flashes = reduced;
            air.begin(&g, 0.);
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            Painter::begin(&g, &mut mesh).combat(&mut air);
            assert_eq!(air.effect_counts().2, expected);
        }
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
    fn flamer_stream_connects_the_visible_nozzle_to_the_contact_then_clears() {
        for width in [120., 480.] {
            let mut g = Game::default();
            g.launch(Room::Practice);
            g.view.state.phase = Phase::Playing;
            g.zoom = g.zoom_for_width(width);
            g.focus_point([0., 0.]);
            let gun = CombatUnit {
                id: 1,
                owner: 0,
                airborne: false,
                pos: [-23., 0.],
                kind: catalog()
                    .units
                    .iter()
                    .position(|u| u.id == "sdf_engineer")
                    .unwrap(),
            };
            let event = CombatEvent {
                id: 1,
                tick: 1,
                source: Some(Launch::new(gun, 1)),
                impact: Some(Impact {
                    pos: [23., 0.],
                    unit: None,
                    outcome: Outcome::Unaffected,
                }),
            };
            g.feedback.playback(&[event], 0., true);
            for age in [0.03, 0.16, 0.31] {
                g.settings.reduced_flashes = age > 0.1;
                g.feedback.active[0].age = age;
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
                let mut painter = Painter::begin(&g, &mut mesh);
                let tip = painter.contact(gun.pos, Some(gun)).0 + Vec3::X * g.scale();
                painter.muzzles.insert((gun.id, 1), tip.into());
                painter.combat(&mut default());
                painter.ink.finish(&mut mesh);
                let points = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                if age > 0.3 {
                    assert!(points.is_empty());
                    continue;
                }
                let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                    mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
                else {
                    panic!()
                };
                assert!(
                    colors
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|face| face[0] != face[3])
                );
                if g.settings.reduced_flashes {
                    assert!(colors.iter().flatten().all(|c| (0.0..=1.).contains(c)));
                }
                for x in [0., 9., 18., 27., 36., 45.] {
                    assert!(
                        points
                            .iter()
                            .any(|p| ((p[0] - tip.x) / g.scale() - x).abs() < 3.),
                        "missing stream at {x} m after {age} s"
                    );
                }
                // The rolling flame must still be wide at ground contact.
                assert!(points.iter().any(|p| {
                    (p[0] - tip.x) > 43. * g.scale() && (p[2] - tip.z).abs() > 0.4 * g.scale()
                }));
            }
            for partial in [
                CombatEvent {
                    source: None,
                    ..event
                },
                CombatEvent {
                    impact: None,
                    ..event
                },
            ] {
                g.feedback.active[0].event = partial;
                g.feedback.active[0].age = 0.16;
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
                let mut painter = Painter::begin(&g, &mut mesh);
                painter.combat(&mut default());
                painter.ink.finish(&mut mesh);
                assert_eq!(mesh.count_vertices(), 0);
            }
        }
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
    fn laser_misses_clear_the_hull_and_only_glances_reflect() {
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
                let miss = render(id, Outcome::Miss, age);
                assert!(miss != glance);
                assert!(miss.iter().all(|v| v.x < 60.));
                if age == 0. {
                    assert!(miss.iter().any(|v| v.x > 30. && v.z.abs() > 8.));
                }
            }
        }
        let sky = render(133, Outcome::Glance, 0.);
        assert!(
            sky.iter().any(|v| v.x > 70. && v.y > 50.),
            "beam stopped at the hull"
        );
        let ground = render(163, Outcome::Glance, 0.);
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
    fn earthwork_dust_stays_small_enough_to_read_the_falling_walls() {
        for half in [vec2(2., 4.), vec2(3., 3.)] {
            for bank in 0..16 {
                let (_, radius, _) = collapse_bank(half, bank, 0.53, 0.31).unwrap();
                assert!(radius < half.min_element(), "dust obscures site {half:?}");
            }
        }
    }

    #[test]
    fn impact_rubble_dust_reaches_all_four_walls_before_settling() {
        let half = vec2(22., 10.);
        assert!(collapse_bank(half, 0, 0.20, 0.31).is_none());
        assert!(collapse_bank(half, 0, 0.88, 0.31).is_none());
        for bank in 0..16 {
            let (offset, radius, opacity) = collapse_bank(half, bank, 0.49, 0.31).unwrap();
            let wall = offset.abs() - half;
            assert!(wall.max_element() > 0. && wall.min_element() < 0.);
            assert!(radius < 12. && (0.1..1.).contains(&opacity));
        }
    }

    #[test]
    fn a_helicopter_shot_during_landing_flashes_at_the_recorded_height() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(300.);
        let fall = isle_rules::AircraftFall::new(2, g.state().tick, [-3460., 812.], [5., 0.], 8.);
        g.focus_point(fall.origin);
        let kind = catalog().units.iter().position(|u| u.helicopter).unwrap();
        g.view.state.falls.push(fall);
        g.view.state.combat.push(CombatEvent {
            id: 71,
            tick: fall.start,
            source: None,
            impact: Some(Impact {
                pos: fall.origin,
                unit: Some(CombatUnit {
                    id: fall.id,
                    kind,
                    owner: 1,
                    airborne: true,
                    pos: fall.origin,
                }),
                outcome: Outcome::Destroyed,
            }),
        });
        g.feedback.update(&g.view.state, 0, 0.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let centre = wrecks::airframe(&g, fall, 0.).unwrap()
            + Vec3::Y * (models::Kind::Lift.metres() * g.scale())
            + painter.eye * 1.02;
        painter.combat(&mut default());
        painter.ink.finish(&mut mesh);
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(points.len() > 50);
        assert!(
            points
                .iter()
                .all(|v| (v[1] - centre.y).abs() < 10. * g.scale())
        );
    }

    #[test]
    fn impact_airborne_loss_leaves_falling_debris_after_the_flash() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(300.);
        let target = CombatUnit {
            id: 2,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "vanguard_raven_hunter")
                .unwrap(),
            owner: 1,
            airborne: true,
            pos: [0., 0.],
        };
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let contact = painter.contact(target.pos, Some(target));
        let hit = Impact {
            pos: target.pos,
            unit: Some(target),
            outcome: Outcome::Destroyed,
        };
        painter.impact(hit, contact, 0.8, 0.42, FIRE, &mut default());
        painter.ink.finish(&mut mesh);
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(points.len() >= 12);
        assert!(points.iter().any(|p| p[1] < contact.0.y - 8. * g.scale()));
        assert!(points.iter().all(|p| p[1] > contact.0.y - 42. * g.scale()));
    }

    #[test]
    fn impact_keeps_mortar_and_heavy_salvo_distinct_at_map_scale() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = 1.;
        let pos = [0., 0.];
        g.focus_point(pos);
        let extent = |g: &mut Game, radius, age| {
            let hit = Impact {
                unit: None,
                pos,
                outcome: Outcome::Detonation {
                    kind: ShellKind::Howitzer,
                    radius,
                },
            };
            g.feedback.active = vec![Effect {
                event: CombatEvent {
                    id: 3,
                    tick: 1,
                    source: None,
                    impact: Some(hit),
                },
                age,
                flight: Default::default(),
            }];
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(g, &mut mesh);
            let centre = painter.ground(Vec2::ZERO) + painter.eye * 1.02;
            let pixel = painter.pixel;
            painter.combat(&mut default());
            painter.ink.finish(&mut mesh);
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .map(|&p| {
                    (Vec3::from(p) - centre)
                        .reject_from_normalized(OVERLAY)
                        .length()
                        / pixel
                })
                .fold(0., f32::max)
        };
        let light = extent(&mut g, 20, 0.08);
        let heavy = extent(&mut g, 60, 0.08);
        assert!(
            light > 2. && heavy > light * 1.25 && heavy < 16.,
            "{light} vs {heavy}"
        );
        assert!(extent(&mut g, 60, 0.38) > 2.);
        assert_eq!(extent(&mut g, 60, 1.25), 0.);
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
    fn close_howitzer_round_stays_visible_without_dwarfing_a_roof() {
        let points = sighting_pixels(ShellKind::Howitzer, 150., 0., Vec3::X);
        let length = points.iter().map(|p| p.x.abs()).fold(0., f32::max);
        assert!((9.0..=34.).contains(&length), "shell length {length} px");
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
