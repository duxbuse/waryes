//! A discharge lifts loose material under the brake or behind the tube.
//! The round may already have landed before the dust settles.
use super::*;
use audio::Sound;

#[derive(Default)]
pub(super) struct Dust {
    tip: Vec2,
    side: Vec2,
    age: f32,
    backblast: bool,
}

impl Air {
    pub(in crate::field) fn muzzle_pressure(
        &mut self,
        event: u32,
        tip: Vec2,
        axis: Vec2,
        span: f32,
        age: f32,
        kind: Sound,
    ) {
        // Only the first observed tip counts. Neither recoil nor a moving
        // chassis should pull the dust along behind it.
        if self.detail <= 0. || self.pressure.current.len() >= 12 {
            return;
        }
        let backblast = matches!(kind, Sound::Launcher | Sound::Missile);
        let side = match kind {
            // A near-vertical mortar has almost no horizontal projection.
            Sound::Mortar => axis.normalize_or(Vec2::X).perp() * span * 0.72,
            _ => {
                let Some(axis) = axis.try_normalize() else {
                    return;
                };
                axis.perp() * span
            }
        };
        self.pressure.current.entry(event).or_insert(Dust {
            tip,
            side,
            age,
            backblast,
        });
    }

    pub(super) fn advance_pressure(&mut self, g: &Game, dt: f32) {
        let dt = self.pressure.begin(g, dt);
        if self.detail <= 0. || self.pressure.previous.is_empty() {
            return;
        }
        let mut previous = std::mem::take(&mut self.pressure.previous);
        for (event, mut dust) in previous.drain() {
            dust.age += dt;
            let lifetime = if dust.backblast { 0.7 } else { 0.56 };
            if dust.age < lifetime {
                dust.draw(g, self, feedback::shot_seed(event));
                self.pressure.current.insert(event, dust);
            }
        }
        self.pressure.previous = previous;
    }
}

impl Dust {
    fn draw(&self, g: &Game, air: &mut Air, seed: f32) {
        let m = g.scale();
        // Sample the surface at the rear of the tube, where the jet
        // reaches the ground. A road sheds less dust than bare soil.
        let rear = self.side.perp();
        let start = if self.backblast {
            self.tip + rear * 2.45
        } else {
            self.tip
        };
        let centre = (start / m).to_array();
        if !g.map().ground(centre) {
            return;
        }
        let (tint, strength) = if g.map().road(centre) {
            (vec3(0.46, 0.43, 0.40), 0.47)
        } else {
            (effects::dust_colour(g.map_id()), 0.91)
        };
        let size = self.side.length();
        for sign in [-1., 1.] {
            for i in 0..3 {
                let wave = i as f32;
                let phase = (seed * 3. + wave * 0.38 + 0.18 * sign).fract().abs();
                let duration = if self.backblast { 0.57 } else { 0.42 };
                let t = (self.age - 0.012 - 0.019 * wave) / (duration + 0.08 * phase);
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                // Fast outer banks peel away first. Slower material stays
                // near the launcher and fills in the throat of the fan.
                let (reach, spread, radius, lift) = if self.backblast {
                    let speed = 6.2 - wave * 2.32 + phase * 0.82;
                    (
                        speed * t.sqrt(),
                        0.09 + (speed * 0.29 + phase * 0.48) * t.sqrt(),
                        size * (0.54 + 1.19 * t + 0.26 * phase),
                        0.48 + t * 0.46,
                    )
                } else {
                    (
                        0.21 * (wave - 1.) + 0.25 * t,
                        0.34 + (2.61 + phase * 0.77) * t.sqrt(),
                        size * (0.34 + 0.61 * t + 0.20 * phase),
                        0.48,
                    )
                };
                let p = start
                    + self.side * (spread * sign)
                    + rear * reach
                    + vec2(0.54, 0.84) * m * t * t;
                let height = terrain::surface(g, p) + lift * radius;
                air.billow(
                    vec3(p.x, height, p.y),
                    radius,
                    tint * (0.82 + 0.3 * phase),
                    strength * (t * 9.).min(1.) * (1. - t).powi(2),
                    Some(phase * 6. + sign * t),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{CombatEvent, CombatUnit, Launch, ShotStage};

    const SITE: Vec2 = vec2(-3487., 812.);

    fn launch_view() -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.reduced_flashes = true;
        g.settings.quality = settings::Quality::High;
        g.yaw = 0.75;
        g.zoom = g.zoom_for_width(120.);
        g.focus_point(SITE.into());
        g
    }

    fn firing_unit(profile: &str) -> CombatUnit {
        CombatUnit {
            id: 1,
            owner: 0,
            pos: SITE.into(),
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == profile)
                .unwrap(),
        }
    }

    fn launch_frame(g: &mut Game, shot: Launch, tip: Option<Vec2>) -> Air {
        launch_socket(
            g,
            shot,
            tip.map(|p| vec3(p.x, terrain::surface(g, p), p.y).into()),
        )
    }

    fn launch_socket(g: &mut Game, shot: Launch, socket: Option<Muzzle>) -> Air {
        g.feedback.active = vec![feedback::Effect {
            event: CombatEvent {
                id: 7,
                tick: 1,
                source: Some(shot),
                impact: None,
            },
            age: 0.,
            flight: default(),
        }];
        let mut air = Air::default();
        air.begin(g, 0.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(g, &mut mesh);
        if let Some(mut muzzle) = socket {
            muzzle.tip += painter.eye * 1.02;
            painter.muzzles.insert((shot.unit.id, shot.slot), muzzle);
        }
        painter.combat(&mut air);
        g.feedback.active.clear();
        air
    }

    #[test]
    fn source_only_salvos_push_back_along_the_rotated_rack_from_every_cell() {
        let mut g = launch_view();
        for profile in ["sdf_barrage_launcher", "sdf_vortex_missile"] {
            let unit = firing_unit(profile);
            let rack = stations::build(
                models::outfit(0, &catalog().units[unit.kind]).details,
                |_| 0,
            );
            let body = Transform::from_translation((SITE * g.scale()).extend(0.).xzy())
                .with_rotation(Quat::from_rotation_y(-0.6))
                .with_scale(Vec3::splat(g.scale()));
            for index in 0..8 {
                let mut socket = None;
                stations::draw(
                    &rack,
                    body,
                    |_| models::Action {
                        index,
                        turret: 0.85,
                        ..default()
                    },
                    |_, _| {},
                    |slot, tip| {
                        if slot == 0 {
                            socket = Some(tip);
                        }
                    },
                );
                let air = launch_socket(&mut g, Launch::new(unit, 0), socket);
                let back = air.pressure.current[&7].side.perp().normalize();
                assert!(
                    back.dot(-Vec2::from_angle(1.45)) > 0.999,
                    "{profile} {index} {back:?}"
                );
            }
        }
    }

    #[test]
    fn backblast_needs_a_visible_ground_tube_at_discharge_and_near_detail() {
        let mut g = launch_view();
        let tip = Some((SITE + Vec2::X * 3.) * g.scale());
        let shot = Launch::new(firing_unit("vanguard_missile_tank"), 0);
        let landed = Launch {
            stage: ShotStage::Landed,
            ..shot
        };
        let aircraft = CombatUnit {
            airborne: true,
            ..firing_unit("sdf_falcon_aa")
        };
        for (report, socket) in [
            (shot, None),
            (landed, tip),
            (Launch::new(aircraft, 0), tip),
            (Launch::new(shot.unit, 1), tip),
        ] {
            assert!(
                launch_frame(&mut g, report, socket)
                    .pressure
                    .current
                    .is_empty()
            );
        }
        // A visible tube without an observed target can still displace soil.
        assert_eq!(launch_frame(&mut g, shot, tip).pressure.current.len(), 1);
        g.settings.quality = settings::Quality::Low;
        assert!(launch_frame(&mut g, shot, tip).pressure.current.is_empty());
    }

    #[test]
    fn launch_pressure_follows_the_firing_slot_and_stays_at_the_observed_tube() {
        let mut g = launch_view();
        let m = g.scale();
        for (profile, slot, offset, width) in [
            ("vanguard_missile_tank", 0, vec2(3.36, 2.24), 480.),
            ("sdf_barrage_launcher", 0, vec2(4.6, -2.5), 120.),
            ("sdf_vortex_missile", 0, Vec2::ZERO, 480.),
            ("sdf_mortar_team", 0, Vec2::ZERO, 120.),
            ("sdf_centurion_mk3", 2, vec2(1., 1.), 120.),
        ] {
            g.zoom = g.zoom_for_width(width);
            let shot = Launch {
                stage: ShotStage::Flying {
                    aim: (SITE + Vec2::X * 107.).into(),
                    target: None,
                    landing: 30,
                },
                ..Launch::new(firing_unit(profile), slot)
            };
            let tip = (SITE + offset) * m;
            let mut air = launch_frame(&mut g, shot, Some(tip));
            air.begin(&g, 0.09);
            air.begin(&g, 0.09);
            assert!(!air.clouds.is_empty(), "{profile}");
            let bank = air.clouds.iter().map(|(p, ..)| (p.xz() - tip) / m);
            assert!(bank.clone().any(|d| d.y > 1.) && bank.clone().any(|d| d.y < -1.));
            if profile == "sdf_mortar_team" {
                assert!(bank.clone().all(|d| d.length() < 3.));
            } else {
                assert!(bank.clone().all(|d| d.x < -4.));
                assert!(bank.clone().any(|d| d.x < -10.));
            }
            let frozen = air.clouds.clone();
            g.paused = true;
            air.begin(&g, 0.09);
            assert_eq!(air.clouds, frozen);
            g.paused = false;
            for _ in 0..8 {
                air.begin(&g, 0.09);
            }
            assert!(air.clouds.is_empty());
        }
    }

    #[test]
    fn muzzle_dust_leaves_the_observed_barrel_and_outlives_the_shot() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.settings.reduced_flashes = true;
        g.zoom = g.zoom_for_width(180.);
        let pos = [-3480., 812.];
        g.focus_point(pos);
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            pos,
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
        };
        let tip = (Vec2::from(pos) + Vec2::X * 10.) * g.scale();
        assert!(g.map().ground((tip / g.scale()).into()));
        let launch = Launch::new(unit, 0);
        let sample = |air: &mut Air, g: &Game, seen, dt| {
            air.begin(g, dt);
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(g, &mut mesh);
            if seen {
                let point = painter.ground(tip) + Vec3::Y * 4. * g.scale();
                painter
                    .muzzles
                    .insert((unit.id, 0), (point + painter.eye * 1.02).into());
            }
            painter.combat(air);
        };
        for (shot, seen, expected) in [
            (
                Launch {
                    stage: ShotStage::Landed,
                    ..launch
                },
                true,
                false,
            ),
            (launch, false, false),
            (launch, true, true),
        ] {
            g.feedback.active.push(feedback::Effect {
                event: CombatEvent {
                    id: 1,
                    tick: 1,
                    source: Some(shot),
                    impact: None,
                },
                flight: Default::default(),
                age: 0.,
            });
            let mut air = Air::default();
            sample(&mut air, &g, seen, 0.);
            g.feedback.active.clear();
            for _ in 0..2 {
                sample(&mut air, &g, false, 0.09);
            }
            assert_eq!(!air.clouds.is_empty(), expected);
            if expected {
                // Keep the dense core clear of the soil so the contact
                // fades into grass instead of drawing a hard lower edge.
                for &(p, radius, ..) in &air.clouds {
                    assert!(p.y - terrain::surface(&g, p.xz()) >= 0.4 * radius);
                }
                for sign in [-1., 1.] {
                    assert!(air.clouds.iter().any(|(p, ..)| {
                        let offset = (p.xz() - tip) / g.scale();
                        sign * offset.y > 4.
                            && offset.x.abs() < 2.
                            && p.y - terrain::surface(&g, p.xz()) < 1.5 * g.scale()
                    }));
                }
            }
            for _ in 0..8 {
                sample(&mut air, &g, false, 0.09);
            }
            assert!(air.clouds.is_empty());
        }
    }
}
