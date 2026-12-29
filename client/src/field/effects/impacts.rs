//! Contact geometry from the filtered discharge. Keep the reported landing
//! point when available and scatter only misses aimed at the unit centre.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Surface {
    Soil,
    Water,
    Air,
}

#[derive(Clone, Copy)]
pub(super) struct Strike {
    pub pos: Vec3,
    pub size: f32,
    weapon: Option<Sound>,
    laser: bool,
    surface: Surface,
    forward: Vec3,
    seed: f32,
}

fn lateral(seed: f32) -> f32 {
    if seed < 0.5 { -1. } else { 1. }
}

// A single stable point for the tracer end, spray and plume. Never aim
// through the model on a miss, even if the camera turns during the flight.
pub(super) fn landing(
    hit: Impact,
    axis: Vec2,
    weapon: Option<Sound>,
    seed: f32,
    tick: u32,
    gun_id: u32,
) -> Vec2 {
    let target = Vec2::from(hit.pos);
    // Excavating misses and ground orders already carry a world coordinate.
    let Some(unit) = hit.unit.filter(|u| u.pos == hit.pos) else {
        return target;
    };
    let metres = models::classify(&catalog().units[unit.kind]).metres();
    let clearance = if unit.airborne {
        4.8 * metres
    } else {
        (3.4 * metres).max(6.)
    };
    if weapon == Some(Sound::Hull) {
        // Walk a burst around the near edge. Firing time keeps consecutive
        // rounds together even when other guns fire between them.
        let period = 3 * isle_rules::HZ;
        let phase = (tick % period) as f32 / period as f32 + 2. * shot_seed(gun_id);
        let angle = 1.2 * (phase * std::f32::consts::TAU).sin();
        let (across, short) = angle.sin_cos();
        return target + (axis.perp() * across - axis * short) * (clearance + seed * 0.45);
    }
    let scatter = match weapon {
        Some(Sound::Artillery | Sound::Mortar | Sound::Bomb) => 8.,
        Some(Sound::Launcher | Sound::Missile | Sound::Cannon) => 4.,
        _ => 1.,
    };
    let across = clearance + scatter * (0.4 + (seed * 11.).fract());
    let along = clearance * ((seed * 17.).fract() - 0.6);
    target + axis.perp() * (across * lateral(seed)) + axis * along
}

pub(super) fn approach(hit: Impact, launch: Option<Launch>, seed: f32) -> Vec2 {
    launch
        .and_then(|s| (Vec2::from(hit.pos) - Vec2::from(s.unit.pos)).try_normalize())
        .unwrap_or_else(|| Vec2::from_angle(seed * std::f32::consts::TAU))
}

impl Strike {
    pub(super) fn new(painter: &Painter<'_>, hit: Impact, shot: Option<&Shot>, seed: f32) -> Self {
        let weapon = shot.map(|s| s.kind);
        let axis = approach(hit, shot.map(|s| s.launch), seed);
        let laser = shot.is_some_and(|s| crate::feedback::laser(s.launch));
        let airborne = hit.unit.is_some_and(|u| u.airborne);
        let mut surface = if airborne {
            Surface::Air
        } else {
            Surface::Soil
        };
        let forward = vec3(axis.x, 0., axis.y);
        let scale = painter.g.scale();
        let (mut pos, size) = painter.contact(hit.pos, hit.unit);
        if hit.outcome == Outcome::Miss {
            let mark = landing(
                hit,
                axis,
                weapon,
                seed,
                shot.map_or(0, |s| s.tick),
                shot.map_or(0, |s| s.launch.unit.id),
            );
            if airborne {
                let offset = (mark - Vec2::from(hit.pos)) * scale;
                let jitter = if weapon == Some(Sound::Hull) { 1. } else { 13. };
                pos += vec3(offset.x, scale * (seed - 0.5) * jitter, offset.y);
            } else {
                let map = painter.g.map();
                if map.shore(mark.to_array()) < 0. && !map.road(mark.to_array()) {
                    surface = Surface::Water;
                }
                pos = painter.ground(mark * scale) + painter.eye * 1.02;
            }
        } else if hit.outcome == Outcome::Glance && shot.is_some() {
            // Catch the edge of the near plate instead of the centre of the hull.
            let edge = if laser { size.min(scale * 4.2) } else { size };
            pos += (glance_side(forward, seed, laser) * 0.75 - forward) * edge;
        }
        Self {
            pos,
            size,
            weapon,
            laser,
            surface,
            forward,
            seed,
        }
    }

    fn explosive(self) -> bool {
        matches!(
            self.weapon,
            Some(Sound::Launcher | Sound::Missile | Sound::Artillery | Sound::Mortar | Sound::Bomb)
        )
    }

    fn energy(self) -> bool {
        matches!(self.weapon, Some(Sound::Energy | Sound::Lance))
    }

    // A compact, irregular patch of incandescent material. It stretches along
    // the incident ray on terrain and faces the camera on a vehicle.
    fn glint(self, painter: &mut Painter<'_>, p: Vec3, radius: f32, tint: Vec3, ground: bool) {
        let (along, across) = if ground {
            (self.forward, self.forward.cross(Vec3::Y) * 0.42)
        } else {
            (
                painter.screen_direction(self.seed),
                painter.screen_direction(self.seed + 0.25) * 0.71,
            )
        };
        let ring = std::array::from_fn::<_, 9, _>(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 9.).sin_cos();
            let ripple = (i as f32 * 2.41 + self.seed * 9.).cos();
            p + (along * (0.2 + c) + across * s) * radius * (0.84 + 0.21 * ripple)
        });
        for i in 0..9 {
            let heat = 0.48 + 0.33 * (i as f32 * 1.57 + self.seed).sin();
            painter
                .ink
                .tri(p, ring[i], ring[(i + 1) % 9], painter.glow(tint * heat));
        }
    }

    pub(super) fn miss(self, painter: &mut Painter<'_>, air: &mut atmosphere::Air, t: f32) {
        use Sound::*;
        let m = painter.g.scale();
        let close = painter.g.metres_per_pixel() < 12.;
        let radius = match self.weapon {
            Some(Artillery | Bomb) => 6.5,
            Some(Missile | Mortar | Launcher) => 4.8,
            Some(Cannon | Lance) => 3.4,
            Some(Flamer) => 2.7,
            Some(Hull | Energy) => 1.9,
            _ => 1.3,
        };
        let r = (radius * m).max(painter.pixel * if self.explosive() { 2.6 } else { 1.35 });
        let airburst = self.surface == Surface::Air;
        if airburst && !self.explosive() {
            // A bullet or beam simply goes wide at the target's altitude.
            return;
        }
        let water = self.surface == Surface::Water;
        if self.laser && !water {
            // The beam heats a narrow patch of earth. Only contact with
            // armour can throw a reflected ray and a fan of sparks.
            let heat = (1. - t * 3.6).max(0.);
            if heat > 0. {
                self.glint(
                    painter,
                    self.pos,
                    0.43 * r * heat.sqrt(),
                    PLASMA * heat,
                    true,
                );
                let ground = self.pos - painter.eye * 1.02;
                air.flash(ground, 1.7 * r, PLASMA, 0.16 * heat);
                air.spill(ground + Vec3::Y * (0.44 * r), 2. * r, PLASMA, 0.46 * heat);
            }
            for i in 0..3 {
                let phase = self.seed + i as f32 * 0.36;
                let vapour =
                    self.forward * (0.67 * phase + 0.36 * t) + Vec3::Y * (0.4 + phase.fract()) * t;
                air.billow(
                    self.pos + r * vapour,
                    r * (0.51 + 0.84 * t),
                    vec3(0.54, 0.68, 0.73),
                    0.64 * (1. - t).powi(2),
                    Some(phase * 6. + t),
                );
            }
            return;
        }
        let energy = self.energy();
        let hot = energy || self.explosive() || self.weapon == Some(Flamer);
        if hot && !water && t < 0.27 {
            let fade = 1. - t / 0.27;
            let tint = if energy { PLASMA } else { FIRE };
            let contact = self.pos - painter.eye * 1.02;
            let light = if airburst {
                contact
            } else {
                air.flash(contact, r * 2.8, tint, 0.21 * fade);
                contact + Vec3::Y * (0.62 * r)
            };
            air.spill(light, 2.8 * r, tint, 0.74 * fade);
            self.glint(painter, self.pos, r * 0.67 * fade, tint, false);
            painter.puff(
                self.pos + painter.eye * m * 0.1,
                r * 0.26 * fade,
                WHITE,
                self.seed,
            );
        }
        if close && self.explosive() && !water {
            painter.fireball(self.pos, r * 1.38, t, self.seed, FIRE, air);
            if !airburst {
                painter.blast_dust(self.pos, r, t, self.seed, Ejecta::Soil, air);
            }
            self.spray(painter, r, t, true);
            return;
        }
        if close && water {
            let ring = Base::flat(self.pos, r);
            ring.arc(
                &mut painter.ink,
                0.28 + 1.7 * t.sqrt(),
                0.1 * (1. - t),
                0.0..1.0,
                vec3(0.52, 0.8, 0.9) * (1. - t),
            );
        }
        // The reported position is the crater centre. Eject soil from
        // there along the incoming trajectory, without a second offset.
        if close && !water && self.weapon == Some(Cannon) {
            let floor = self.pos - painter.eye * 1.02;
            if painter.g.map().cleared((floor.xz() / m).into()) {
                let side = Vec3::Y.cross(self.forward);
                // Only the landing report tells us which side was missed.
                // Leave the last stretch of the round's wake on that ray,
                // fading from the tail into the moving soil.
                if t < 0.18 {
                    let fade = 1. - t / 0.18;
                    for i in 0..8 {
                        let f = (i as f32 + 1.) / 8.;
                        let wake = -self.forward * (f * 4.1) + Vec3::Y * (0.45 + 0.87 * f);
                        air.billow(
                            floor + wake * r,
                            r * (0.29 + 0.12 * f + 1.31 * t),
                            vec3(0.66, 0.57, 0.46),
                            0.52 * (1. - f * 0.9) * fade,
                            Some(self.seed + 2.4 * f),
                        );
                    }
                }
                for i in 0..11 {
                    let n = i as f32;
                    let a = (self.seed + 0.382 * n) * std::f32::consts::TAU;
                    let (s, c) = a.sin_cos();
                    let u = (t / (0.67 + 0.33 * (n * 0.73).fract())).min(1.);
                    let across =
                        (self.forward * (0.63 + 1.34 * c) + side * (1.26 * s)) * (0.16 + u.sqrt());
                    let up = Vec3::Y * (0.56 + (3.9 + 2.9 * c) * u * (1. - u));
                    let dust = vec3(0.37, 0.25, 0.15) * (0.88 + 0.24 * c + 0.45 * u);
                    air.billow(
                        floor + r * (across + up),
                        r * (1.01 + 1.27 * u),
                        dust,
                        0.92 * (1. - u),
                        Some(a + s * u),
                    );
                }
                self.spray(painter, r, t, true);
                return;
            }
        }
        self.spray(painter, r, t, close);
        // Smoke billows rise and spread after the debris has fallen. The
        // atmosphere mesh supplies soft edges at close zoom.
        let cloud = if water {
            vec3(0.70, 0.87, 0.97)
        } else if self.explosive() || self.weapon == Some(Flamer) {
            vec3(0.042, 0.033, 0.027) + Vec3::splat(0.08 * t)
        } else if energy {
            vec3(0.39, 0.62, 0.72)
        } else {
            vec3(0.65, 0.46, 0.27)
        };
        let count = if self.explosive() { 7 } else { 3 };
        for i in 0..count {
            let a = self.seed + i as f32 * 0.382;
            let outward = Vec2::from_angle(a * std::f32::consts::TAU);
            let drift = vec3(outward.x, 0., outward.y) * (0.08 + t * 0.87);
            let lift = Vec3::Y * t * (1.4 + 2.7 * a.fract());
            let centre = self.pos + (drift + lift + Vec3::X * t * t * 0.68) * r;
            air.cloud(centre, r * (0.48 + t * 1.65), cloud, 0.88 * (1. - t));
        }
    }

    fn spray(self, painter: &mut Painter<'_>, r: f32, t: f32, close: bool) {
        let water = self.surface == Surface::Water;
        let air = self.surface == Surface::Air;
        let count = if !close {
            3
        } else if self.explosive() {
            13
        } else {
            6
        };
        let axis = if self.explosive() || self.weapon.is_none() {
            Vec3::ZERO
        } else {
            self.forward
        };
        for i in 0..count {
            let a = self.seed + i as f32 * 0.382;
            let speed = (a * 7.2).fract();
            let phase = t / (0.58 + speed * 0.42);
            if phase >= 1. {
                continue;
            }
            let scatter = Vec2::from_angle(a * std::f32::consts::TAU);
            let reach = if self.explosive() { 2.1 } else { 1. };
            let out = vec3(scatter.x, 0., scatter.y) * (0.66 + speed) * reach + axis * 1.45;
            let arc = |u: f32| {
                let rise = if air {
                    u * (3. * speed - 1.5 - u)
                } else {
                    4. * u * (1. - u) * (0.6 + speed) * if water { 2. } else { 1. }
                };
                self.pos + r * (out * u + Vec3::Y * rise)
            };
            let head = arc(phase);
            let tail = arc((phase - 0.12).max(0.));
            let tint = if water {
                vec3(0.60, 0.83, 0.96)
            } else if self.energy() {
                PLASMA * (1. - phase).powi(2)
            } else if self.explosive() || self.weapon == Some(Sound::Flamer) {
                (FIRE * (1. - 2.8 * phase).max(0.)).max(Vec3::splat(0.09))
            } else {
                vec3(0.47, 0.32, 0.18) * (0.42 + speed)
            };
            let width = (painter.pixel * 1.3).max(r * 0.11) * (1. - phase);
            painter.ink.line(tail, head, width, painter.glow(tint));
            if close && i < 3 {
                painter.puff(head, r * 0.16 * (1. - phase), tint * 0.68, a);
            }
        }
    }

    // Keep the bounce in world space so turning the camera cannot flip a
    // ground strike into a sky beam. Only the visible contact emits light.
    fn deflected_beam(self, painter: &mut Painter<'_>, air: &mut atmosphere::Air, t: f32) {
        let fade = 1. - t / 0.40;
        let up = self.seed < 0.5;
        let side = glance_side(self.forward, self.seed, self.laser);
        let m = painter.g.scale();
        let end = if up {
            let ray = self.forward + side * 0.38 + Vec3::Y * (1.22 + self.seed);
            self.pos + ray * (painter.g.span() * 1.5)
        } else {
            let start = self.pos - painter.eye * 1.02;
            let run = (self.forward + side * 0.72) * (m * (14. + self.seed * 5.));
            let ground = painter.ground((start + run).xz());
            let spot = ground + painter.eye * 1.02;
            let r = (1.05 * m).max(painter.pixel * 3.) * fade;
            self.glint(painter, spot, 0.78 * r, PLASMA * fade, true);
            air.flash(ground, r * 3., PLASMA, fade * 0.19);
            air.spill(ground + Vec3::Y * (0.66 * r), r * 3., PLASMA, fade * 0.4);
            spot
        };
        let width = painter.pixel
            * if self.weapon == Some(Sound::Lance) {
                2.6
            } else {
                1.45
            };
        let lift = painter.eye * painter.pixel * 0.2;
        painter.ink.line(
            self.pos,
            end,
            width * fade.sqrt(),
            painter.glow(PLASMA * fade),
        );
        painter.ink.line(
            self.pos + lift,
            end + lift,
            width * 0.42 * fade,
            painter.glow(WHITE * fade),
        );
    }

    pub(super) fn glance(self, painter: &mut Painter<'_>, air: &mut atmosphere::Air, t: f32) {
        let energy = self.energy();
        let heavy = self.weapon.is_some_and(Sound::heavy);
        let r = self.size * if heavy { 1. } else { 0.58 };
        let color = if energy { PLASMA } else { FIRE };
        if t < 0.3 {
            let shine = 1. - t / 0.3;
            if energy || heavy {
                air.spill(self.pos - painter.eye * 1.02, r * 2.2, color, 0.32 * shine);
            }
            self.glint(painter, self.pos, 0.46 * r * shine, color, false);
            painter.puff(
                self.pos + painter.eye * r * 0.05,
                r * 0.19 * shine,
                WHITE,
                self.seed,
            );
        }
        if self.laser && t < 0.40 {
            self.deflected_beam(painter, air, t);
        }
        let side = glance_side(self.forward, self.seed, self.laser);
        let normal = (side + Vec3::Y * 0.62 - self.forward * 0.43).normalize();
        let reflected = (self.forward - Vec3::Y * 0.18).reflect(normal);
        // Only an observed kinetic shot can throw a coherent ricochet.
        if matches!(
            self.weapon,
            Some(Sound::Cannon | Sound::Hull | Sound::Rifle)
        ) && t < 0.62
        {
            let u = t / 0.62;
            let head = self.pos + reflected * r * (0.4 + 13. * u);
            let tail = head - reflected * r * (4. * (1. - u)).min(13. * u);
            let width = painter.pixel.max(r * 0.13) * (1. - u);
            painter
                .ink
                .line(tail, head, 2.1 * width, painter.glow(FIRE));
            painter.ink.line(
                tail.lerp(head, 0.45) + painter.eye * width,
                head + painter.eye * width,
                width,
                painter.glow(WHITE),
            );
            if heavy {
                air.cloud(
                    tail,
                    r * (0.22 + u * 0.38),
                    Vec3::splat(0.69),
                    0.37 * (1. - u),
                );
            }
        }
        let sparks = if heavy && painter.g.metres_per_pixel() < 12. {
            12
        } else {
            5
        };
        for i in 0..sparks {
            let n = i as f32;
            let f = (self.seed + n * 0.618).fract();
            let u = t / (0.5 + f * 0.5);
            if u >= 1. {
                continue;
            }
            let spread = painter.screen_direction(self.seed + n * 0.382);
            let ray = if self.weapon.is_none() {
                spread
            } else {
                reflected + spread * 0.76
            };
            let path =
                |x: f32| self.pos + r * (ray * x * (2.5 + f * 3.5) + Vec3::Y * x * (2. - x * 3.));
            let tint = WHITE.lerp(color, u) * (1. - u);
            painter.ink.line(
                path((u - 0.15).max(0.)),
                path(u + 0.05),
                painter.pixel * 1.65 * (1. - u),
                painter.glow(tint),
            );
        }
    }
}

// Keep the reflected ray on the side it grazes. Either side can throw
// a laser upwards or downwards, independently of the choice of plate.
fn glance_side(forward: Vec3, seed: f32, laser: bool) -> Vec3 {
    let edge = if laser { (seed * 3.).fract() } else { seed };
    forward.cross(Vec3::Y) * lateral(edge)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(airborne: bool) -> Impact {
        let id = if airborne {
            "vanguard_raven_hunter"
        } else {
            "sdf_bastion_mbt"
        };
        let pos = [-2200., 0.];
        Impact {
            pos,
            unit: Some(CombatUnit {
                id: 1,
                owner: 0,
                kind: catalog().units.iter().position(|u| u.id == id).unwrap(),
                pos,
                airborne,
            }),
            outcome: Outcome::Miss,
        }
    }

    #[test]
    fn hull_gun_misses_walk_across_the_near_side_of_the_target() {
        let hit = target(false);
        let centre = Vec2::from(hit.pos);
        let miss =
            |tick, id| landing(hit, Vec2::X, Some(Sound::Hull), shot_seed(id), tick, 1) - centre;
        // The preview burst fires every six ticks, a Bastion every nine.
        for interval in [6, 9] {
            let mut prev = miss(0, 1);
            for i in 1..=30 {
                let p = miss(i * interval, i * 3 + 1);
                assert!(p.distance(prev) < 5., "jump from {prev:?} to {p:?}");
                assert!(p.x < 0. && p.length() > 8.);
                prev = p;
            }
        }
        let burst = (0..9)
            .map(|i| miss(24 + i * 6, 13 + i * 3).y)
            .collect::<Vec<_>>();
        assert!(burst[0] > 6. && burst[8] < -6.);
        assert!(burst.windows(2).all(|w| w[0] > w[1]));
    }

    #[test]
    fn unit_misses_clear_the_hull_but_ground_fire_keeps_the_requested_point() {
        let mut hit = target(false);
        let centre = Vec2::from(hit.pos);
        let miss =
            |impact, axis, seed| landing(impact, axis, Some(Sound::Cannon), seed, 0, 0) - centre;
        for i in 1..24 {
            let seed = (i as f32 * 0.618).fract();
            let v = miss(hit, Vec2::X, seed);
            assert!(v.y.abs() > 6.);
            assert!(v.perp().abs_diff_eq(miss(hit, Vec2::Y, seed), 0.001));
        }
        hit.unit.as_mut().unwrap().pos[0] += 1.;
        assert_eq!(miss(hit, Vec2::Y, 0.1), Vec2::ZERO);
        hit.unit = None;
        assert_eq!(miss(hit, Vec2::Y, 0.1), Vec2::ZERO);
    }

    #[test]
    fn misses_remain_on_the_same_surface_and_in_the_same_place_at_different_zooms() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let make = |g: &Game, hit: Impact| {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let p = Painter::begin(g, &mut mesh);
            let strike = Strike::new(&p, hit, None, 0.7);
            (strike.pos - p.eye * 1.02, strike.surface)
        };
        for airborne in [true, false] {
            let hit = target(airborne);
            let (pos, surface) = make(&g, hit);
            assert!(if airborne {
                surface == Surface::Air
            } else {
                surface == Surface::Soil
            });
            g.yaw += 1.5;
            g.zoom = g.zoom_for_width(200.);
            assert!(pos.abs_diff_eq(make(&g, hit).0, 1e-5));
            let height = g.map().height((pos.xz() / g.scale()).to_array()) * g.scale();
            if airborne {
                assert!(pos.y > height + 20. * g.scale())
            } else {
                assert!((pos.y - height).abs() < 1e-5)
            }
        }
        let mut hit = target(false);
        hit.unit = None;
        hit.pos = (1..90)
            .map(|i| [i as f32 * 100., 1000.])
            .find(|&p| !g.map().ground(p))
            .unwrap();
        assert!(make(&g, hit).1 == Surface::Water);
    }
}
