//! Only the observed parts of a discharge may contribute geometry.
mod projectiles;

use super::*;
use crate::feedback::Flight;
use audio::Sound;
use isle_rules::{CombatUnit, Impact, Launch, Outcome};

// The view faces along -OVERLAY. These axes form a disc in screen space.
const UP: Vec3 = vec3(0., 0.6, -0.8);
const FIRE: Vec3 = vec3(8., 2.4, 0.36);
const WHITE: Vec3 = vec3(6., 5.4, 3.2);
const PLASMA: Vec3 = vec3(0.36, 4.8, 8.);

// Use the same weapon slot and catalogue mapping as the mixer. Neither
// direction nor weapon family is available for an unseen discharge.
struct Shot {
    launch: Launch,
    kind: Sound,
    flight: Flight,
    age: f32,
    seed: f32,
}

impl Shot {
    fn tint(&self) -> Vec3 {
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
    fn burst(&mut self, p: Vec3, radius: f32, tint: Vec3, spokes: usize, seed: f32) {
        let step = 1. / spokes as f32;
        for i in 0..spokes {
            let angle = i as f32 * step + seed;
            let a = p + direction(angle) * radius * 0.36;
            let b = p + direction(angle + step * 0.5) * radius;
            let c = p + direction(angle + step) * radius * 0.36;
            self.ink.quad(p, a, b, c, tint);
        }
    }

    // A low-poly puff with a lit crown rather than an opaque rectangular sprite.
    fn puff(&mut self, p: Vec3, radius: f32, tint: Vec3, seed: f32) {
        for i in 0..7 {
            let a = direction(seed + i as f32 / 7.);
            let b = direction(seed + (i + 1) as f32 / 7.);
            let light = 0.85 + 0.48 * a.dot(UP);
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
            + OVERLAY * 1.02;
        (p, (size * self.g.scale()).max(2. * self.pixel))
    }

    fn glow(&self, tint: Vec3) -> Vec3 {
        if self.g.settings.reduced_flashes {
            tint / tint.max_element().max(1.)
        } else {
            tint
        }
    }

    pub(super) fn combat(&mut self, air: &mut atmosphere::Air) {
        let overview = self.g.metres_per_pixel() > 50.;
        let scale = self.g.scale();
        let bounds = self.visible;
        let projected = |pos: Point, unit: Option<CombatUnit>| {
            let mut p = Vec2::from(pos);
            // The camera projects vertical lift onto the map at 0.6 / 0.8.
            // An aircraft can still be in shot after the ground below leaves it.
            if let Some(u) = unit.filter(|u| u.airborne) {
                p.y -= 0.75 * models::classify(&catalog().units[u.kind]).altitude();
            }
            p * scale
        };
        for effect in &self.g.feedback.active {
            let e = effect.event;
            let age = effect.age;
            let seed = (e.id as f32 * 0.618_034).fract();
            let source = e.source.map(|s| projected(s.unit.pos, Some(s.unit)));
            let target = e.impact.map(|i| projected(i.pos, i.unit));
            let source_visible = source.is_some_and(|p| bounds.contains(p));
            let hit_visible = target.is_some_and(|p| bounds.contains(p));
            let travelling = !overview
                && match effect.flight {
                    Flight::Missile(_) => effect.impact_age() < projectiles::SMOKE_FADE,
                    Flight::Burst(n) => n > 0 && age < 0.26,
                    Flight::Instant => false,
                };
            // Both contacts may be off camera while a round crosses the view.
            if !(source_visible
                || hit_visible
                || travelling
                    && source.zip(target).is_some_and(|(a, b)| {
                        clip(bounds.inflate(80. * scale + 36. * self.pixel), a, b).is_some()
                    }))
            {
                continue;
            }
            let strike = e.impact.map(|hit| self.contact(hit.pos, hit.unit));
            let shot = e.source.map(|launch| Shot {
                launch,
                flight: effect.flight,
                kind: audio::family(&catalog().units[launch.unit.kind].weapons[launch.slot].id)
                    .unwrap_or(Sound::Rifle),
                age,
                seed,
            });
            if let Some(s) = &shot
                && (travelling || age < 0.115 && (s.kind.heavy() || !overview))
            {
                let end = strike
                    .filter(|_| !overview && (travelling || hit_visible))
                    .map(|(p, k)| {
                        if e.impact.is_some_and(|hit| hit.outcome == Outcome::Miss) {
                            let (from, _) = self.contact(s.launch.unit.pos, Some(s.launch.unit));
                            p + (from - p).clamp_length_max(k * 3.)
                        } else {
                            p
                        }
                    });
                if travelling && let Some(end) = end {
                    self.projectile(s, end, air);
                }
                if age < 0.115 {
                    self.fire(s, end, source_visible, air);
                }
            }
            if let (Some(hit), Some((p, k))) = (e.impact, strike) {
                if !hit_visible || overview && hit.outcome != Outcome::Destroyed {
                    continue;
                }
                let t = effect.impact_age() / effect.impact_duration();
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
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
        let radius = k * if heavy { 2.8 } else { 1.4 } * fade;
        if let Some(end) = end {
            let dir = (end - origin).normalize_or_zero();
            if muzzle == origin {
                muzzle += dir * (k * 1.7).min(origin.distance(end) * 0.15);
            }
            let span = end - muzzle;
            let axis = span.normalize_or_zero();
            let side = axis.cross(OVERLAY).normalize_or_zero();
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
            let length = distance.min(reach * self.pixel) * fade;
            let tail = end - axis * length;
            if shot.kind == Flamer {
                for i in 0..8 {
                    let t = i as f32 / 7.;
                    let drift = (shot.age * 20. + i as f32 + shot.seed).sin() * t;
                    let p = tail.lerp(end, t) + side * width * drift;
                    let heat = vec3(3.6, 1.28 - t, 0.08) * fade;
                    self.puff(p, width * (1.4 + t * 3.4), heat, drift);
                }
            } else if rise > 0. {
                // Only the visible end of the arc. The trajectory remains
                // an afterimage and never changes the simulation timing.
                let tangent = (axis - UP * rise).normalize_or_zero();
                let normal = tangent.cross(OVERLAY).normalize_or_zero() * width;
                self.ink
                    .tri(end - tangent * length, end + normal, end - normal, tint);
            } else if energy && matches!(shot.flight, Flight::Instant) {
                self.ink.line(tail, end, 1.75 * width, tint);
                self.ink.line(
                    tail + OVERLAY * 0.002,
                    end + OVERLAY * 0.002,
                    width * 0.65,
                    self.glow(WHITE),
                );
            } else if !rocket && matches!(shot.flight, Flight::Instant) {
                self.ink
                    .tri(tail, end + side * width, end - side * width, tint);
            }
            if source_visible && heavy {
                // Flash from the moving barrel, flaring along its bore.
                let bore = (axis + UP * rise).normalize_or_zero();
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
                let ground = self.ground((muzzle - OVERLAY * 1.02).xz());
                air.flash(ground, k * 6., shot.tint(), fade * 0.48);
            }
            self.burst(muzzle, radius, tint, if energy { 4 } else { 6 }, shot.seed);
            if heavy {
                self.burst(
                    muzzle + OVERLAY * 0.003,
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
        match hit.outcome {
            Outcome::Unaffected => (),
            Outcome::Miss if airborne => (),
            Outcome::Miss => {
                // The rules give no miss bearing. Leave the hull clear and
                // raise a loose ring of dust at ground level around it.
                let ground = self.ground(Vec2::from(hit.pos) * self.g.scale()) + OVERLAY * 1.015;
                for i in 0..5 {
                    let dir = direction(seed + 0.2 * i as f32);
                    let a = ground + (dir * Vec3::new(1., 0.55, 0.55)) * k * (2.2 + t);
                    let b = a + (UP + dir * 0.4) * k * (0.4 + t);
                    let ochre = vec3(0.51, 0.39, 0.24);
                    self.ink.line(a, b, w * 1.6 * (1. - t), ochre);
                    if detail {
                        self.puff(b, k * (0.45 + t) * (1. - t), ochre, seed);
                    }
                }
            }
            Outcome::Glance => {
                // Glancing sparks skim past the silhouette without revealing
                // a hidden gun's location. The angle is purely cosmetic.
                let side = if seed > 0.5 { 1. } else { -1. };
                for i in 0..3 {
                    let ray = direction(
                        side * (0.08 + i as f32 * 0.032) + if side < 0. { 0.5 } else { 0. },
                    );
                    let offset = (0.6 + 3.6 * t) * k;
                    let length = (2.4 - i as f32 * 0.5) * k * (1. - t);
                    self.ink.line(
                        p + ray * offset,
                        p + ray * (offset + length),
                        w * (1. - t),
                        self.glow(WHITE),
                    );
                }
            }
            Outcome::Penetration | Outcome::StructureHit | Outcome::Destroyed => {
                let lost = hit.outcome == Outcome::Destroyed;
                let scale = if lost { 4.2 } else { 2.3 } * k;
                let flash = (1. - t * if lost { 4. } else { 2.5 }).max(0.);
                if detail {
                    // Broken, rising smoke silhouette behind the hot core.
                    for i in 0..3 {
                        let drift = direction(seed + i as f32 / 3.) * 0.42 + UP;
                        let centre = p - OVERLAY * 0.01 + drift * scale * (0.35 + 1.7 * t);
                        let radius = (0.44 + t) * (1. - t) * scale;
                        let tint = Vec3::splat(0.044 + 0.028 * i as f32 + 0.07 * t);
                        self.puff(centre, radius, tint, seed);
                    }
                    if !airborne && lost {
                        let floor =
                            self.ground(Vec2::from(hit.pos) * self.g.scale()) + OVERLAY * 1.015;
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
                            let ray = direction(seed + i as f32 / 5.);
                            let centre = p + (ray * (0.36 + 0.6 * t) + UP * t) * scale;
                            let tint = self.glow(vec3(3., 0.64, 0.06) * (1. - 2. * t));
                            self.puff(centre, scale * (0.54 - 1.08 * t), tint * 0.72, seed);
                        }
                    }
                }
                if flash > 0. {
                    self.burst(p, scale * flash, self.glow(tint), 7, seed);
                    self.burst(
                        p + OVERLAY * 0.005,
                        scale * 0.58 * flash,
                        self.glow(WHITE),
                        5,
                        seed,
                    );
                }
                if lost && t < 0.65 {
                    for i in 0..if detail { 9 } else { 5 } {
                        let ray = direction(seed + i as f32 * 0.382);
                        let centre = p + (ray * (0.52 + t * 2.4) - UP * t * t) * scale;
                        self.ink.line(
                            centre,
                            centre + ray * scale * 0.35,
                            w * (1. - t),
                            self.glow(FIRE * (0.65 - t)),
                        );
                    }
                }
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
            let edge = direction(speed + phase * 1.6) * r * 1.4;
            let corner = edge.cross(OVERLAY) * 0.65;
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
        firing("sdf_centurion_mk3", slot, outcome, age, reduced)
    }

    fn firing(
        profile: &str,
        slot: usize,
        outcome: Option<Outcome>,
        age: f32,
        reduced: bool,
    ) -> Mesh {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.reduced_flashes = reduced;
        g.zoom = g.zoom_for_width(1500.);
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
            source: Some(Launch { unit, slot }),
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
                source: Some(Launch { unit, slot: 0 }),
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
    fn missile_is_visible_in_flight_after_the_muzzle_flash() {
        let mesh = volley(2, Some(Outcome::Unaffected), 0.2, false);
        assert!(
            mesh.count_vertices() > 0,
            "missile disappeared after its flash"
        );
    }

    #[test]
    fn a_mortar_drops_steeply_and_a_flame_broadens_into_a_cone() {
        let extent = |profile, slot, age| {
            let mesh = firing(profile, slot, Some(Outcome::Unaffected), age, true);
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
        let shell = extent("sdf_mortar_team", 0, 0.01);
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
    fn a_hidden_target_never_gets_a_path_and_only_missiles_delay_the_contact() {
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
        assert!(points(1, hit, 0.).iter().any(|p| p[0] > 0.));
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
            assert!(positions.iter().all(|v| v[0].abs() < 0.07));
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
        assert!(paint(Outcome::Penetration, false, false, 0.).0 > hit.0);
        assert!(paint(Outcome::Penetration, false, true, 0.).1 <= 1.);
        assert_ne!(paint(Outcome::Glance, true, false, 0.).0, hit.0);
        assert!(paint(Outcome::Destroyed, true, false, 0.6).0 > 0);
    }
}
