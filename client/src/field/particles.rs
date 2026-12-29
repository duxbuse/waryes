//! Extra close-up detail only. Particle positions never supply game data,
//! spotting, trajectories or smoke cover. Replay uses the main effects mesh.
use super::*;
use bevy_hanabi::{
    EffectAsset, EffectSimulation, EffectSimulationTime, EffectSpawner, HanabiPlugin,
    ParticleEffect,
};
use isle_rules::{LANDING_TICKS, Outcome};

pub(crate) fn install(app: &mut App) {
    app.add_plugins(HanabiPlugin)
        .add_systems(Startup, prepare)
        .add_systems(Update, draw.after(animate));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Dust,
    Snow,
    Embers,
    Fuel,
    Sparks,
    Debris,
}

#[derive(Resource)]
struct Library {
    styles: HashMap<Kind, (Handle<EffectAsset>, EffectSpawner)>,
    dust: Handle<Image>,
}

fn prepare(
    mut commands: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
    mut images: ResMut<Assets<Image>>,
) {
    use Kind::*;
    let styles = [Dust, Snow, Embers, Fuel, Sparks, Debris]
        .into_iter()
        .map(|kind| {
            let asset = effect(kind);
            let spawner = EffectSpawner::new(&asset.spawner);
            (kind, (effects.add(asset), spawner))
        })
        .collect();
    let dust = images.add(terrain::grain::rgba::<64>(|uv| {
        let n = terrain::grain::pigment(uv, 8, 8);
        let density = (1. - 2. * (uv - 0.5).length()).max(0.);
        [255, 255, 255, (density * (200. + 125. * n)) as u8]
    }));
    commands.insert_resource(Library { styles, dust });
}

// Each source owns a single bounded GPU allocation, including a whole
// burst of fragments. Spawning in world space lets an airframe leave a
// trail without dragging already detached particles along with it.
fn effect(kind: Kind) -> EffectAsset {
    use Kind::*;
    use bevy_hanabi::*;
    const M: f32 = 100. / maps::PLAYABLE_SIZE as f32;
    let wash = matches!(kind, Dust | Snow);
    let hot = matches!(kind, Embers | Fuel | Sparks);
    let burst = matches!(kind, Debris | Sparks);
    // Dimensions and initial speeds use map metres. Counts are particles
    // per second for continuing sources or particles per hit for bursts.
    let (count, lifetime, radius, spread, lift, accel, size) = match kind {
        Dust | Snow => (
            84.,
            0.91,
            5.5,
            12.,
            2.7,
            vec3(0.9, -1.8, 0.5),
            vec3(2.1, 1.2, 1.),
        ),
        Embers => (
            38.,
            1.65,
            2.35,
            6.5,
            14.,
            vec3(8., -4., 2.6),
            vec3(0.93, 0.41, 1.),
        ),
        Fuel => (
            102.,
            0.63,
            1.6,
            6.,
            4.,
            vec3(3., -9.8, 1.4),
            vec3(1.1, 0.39, 1.),
        ),
        Sparks => (
            47.,
            0.25,
            1.85,
            68.,
            29.,
            Vec3::NEG_Y * 48.,
            vec3(2.25, 0.39, 1.),
        ),
        Debris => (
            86.,
            1.05,
            4.6,
            31.,
            18.,
            Vec3::NEG_Y * 34.,
            vec3(0.96, 0.61, 1.),
        ),
    };
    let spawner = if burst {
        SpawnerSettings::once(count.into())
    } else {
        SpawnerSettings::rate(count.into())
    };
    let colors = if wash {
        let tint = if kind == Snow {
            vec3(0.82, 0.91, 1.)
        } else {
            vec3(0.55, 0.38, 0.21)
        };
        Gradient::from_keys([
            (0., tint.extend(0.)),
            (0.24, tint.extend(0.48)),
            (1., tint.extend(0.)),
        ])
    } else if hot {
        Gradient::from_keys([
            (0., vec4(5., 2.6, 0.52, 1.)),
            (0.42, vec4(3., 0.55, 0.035, 0.94)),
            (1., vec4(0.71, 0.08, 0.01, 0.)),
        ])
    } else {
        Gradient::from_keys([
            (0., vec4(0.36, 0.16, 0.07, 0.9)),
            (0.24, vec4(0.08, 0.045, 0.021, 1.)),
            (1., vec4(0.17, 0.13, 0.1, 0.)),
        ])
    };
    let writer = ExprWriter::new();
    let scatter = |value: f32| {
        writer.lit(value) * (writer.lit(0.44) + writer.rand(ScalarType::Float) * writer.lit(0.56))
    };
    let position = SetPositionCircleModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        axis: writer.lit(Vec3::Y).expr(),
        radius: scatter(radius * M).expr(),
        dimension: ShapeDimension::Surface,
    };
    let velocity = writer.attr(Attribute::POSITION).normalized() * scatter(spread * M)
        + writer.lit(Vec3::Y) * scatter(lift * M);
    let init_velocity = SetAttributeModifier::new(Attribute::VELOCITY, velocity.expr());
    let age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.).expr());
    let lifetime = SetAttributeModifier::new(Attribute::LIFETIME, scatter(lifetime).expr());
    let force = AccelModifier::new(writer.lit(accel * M).expr());
    let mut module = writer.finish();
    if wash {
        module.add_texture_slot("dust", SlotDimension::D2);
    }
    let round = RoundModifier::ellipse(&mut module);
    let style = EffectAsset::new(96, spawner, module)
        .with_name(format!("{kind:?}"))
        .init(position)
        .init(init_velocity)
        .init(age)
        .init(lifetime)
        .update(force)
        .render(OrientModifier::new(if wash {
            OrientMode::ParallelCameraDepthPlane
        } else {
            OrientMode::AlongVelocity
        }))
        .render(SizeOverLifetimeModifier {
            gradient: Gradient::linear(size * M, size * M * if wash { 3.2 } else { 0.35 }),
            screen_space_size: false,
        })
        .render(ColorOverLifetimeModifier::new(colors));
    if wash {
        style.render(ParticleTextureModifier::new(0))
    } else {
        style.render(round)
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct Source {
    round: u32,
    kind: Kind,
    id: u32,
}

fn rotor_wash(unit: &Unit) -> bool {
    unit.present()
        && catalog().units[unit.kind].helicopter
        && (LANDING_TICKS / 2..LANDING_TICKS).contains(&unit.landing_ticks)
}

fn budget(g: &Game) -> usize {
    use settings::Quality::*;
    if !g.field_open()
        || !g.view.connected
        || g.history.cursor.is_some()
        || g.state().phase != Phase::Playing
        || g.metres_per_pixel() > 1.25
    {
        return 0;
    }
    match g.settings.quality {
        Low => 0,
        Medium => 4,
        High => 10,
        Ultra => 16,
    }
}

fn sources(g: &Game, wanted: &mut Vec<(Source, Vec3)>) {
    wanted.clear();
    let limit = budget(g);
    if limit == 0 {
        return;
    }
    let screen = g.map_viewport();
    let m = g.scale();
    let floor = |pos: Point| {
        let p = Vec2::from(pos) * m;
        vec3(p.x, terrain::surface(g, p), p.y)
    };
    let round = g.state().round;
    let bursts = g.feedback.active.iter().rev().filter_map(|fx| {
        let hit = fx.visual_impact()?;
        if !(0.0..fx.impact_duration()).contains(&fx.impact_age())
            || !screen.contains(g.project(hit.pos))
        {
            return None;
        }
        let (kind, height) = match hit.outcome {
            Outcome::Detonation { .. } | Outcome::Crash { .. } if g.map().ground(hit.pos) => {
                (Kind::Debris, 0.8)
            }
            Outcome::Penetration | Outcome::Destroyed if !g.settings.reduced_flashes => {
                let unit = hit.unit?;
                let class = models::classify(&catalog().units[unit.kind]);
                if unit.airborne || class.squad() {
                    return None;
                }
                (Kind::Sparks, class.metres() * 1.5)
            }
            _ => return None,
        };
        Some((
            Source {
                round,
                kind,
                id: fx.event.id,
            },
            floor(hit.pos) + Vec3::Y * height * m,
        ))
    });
    let rotorcraft = g
        .state()
        .units
        .iter()
        .filter(|u| rotor_wash(u))
        .filter_map(|u| {
            let p = miniature_position(g, u).to_array();
            let kind = if g.map_id() == 3 {
                Kind::Snow
            } else {
                Kind::Dust
            };
            (screen.contains(unit_anchor(g, u, p))
                && screen.contains(g.project(p))
                && g.map().ground(p))
            .then(|| {
                (
                    Source {
                        round,
                        kind,
                        id: u.id,
                    },
                    floor(p) + Vec3::Y * (0.65 * m),
                )
            })
        });
    let fires = wrecks::sites(g).rev().filter_map(|(burn, _)| {
        if g.settings.reduced_flashes || burn.age < 0. || burn.train_owner.is_some() {
            return None;
        }
        let (kind, at) = if let Some(fall) = burn.fall {
            let p = fall.position(burn.age);
            let screen_pos =
                g.project(p) - Vec2::Y * (0.6 * fall.altitude(burn.age) / g.metres_per_pixel());
            if !screen.contains(screen_pos) {
                return None;
            }
            let site = wrecks::airframe(g, fall, burn.age)?;
            if burn.age < fall.duration() {
                (Kind::Fuel, site + Vec3::Y * (3. * m))
            } else if burn.age - fall.duration() < 10. && g.map().ground(p) {
                (Kind::Embers, site + Vec3::Y * (2.5 * m))
            } else {
                return None;
            }
        } else {
            if burn.age >= 10. || !screen.contains(g.project(burn.pos)) {
                return None;
            }
            let scale = models::classify(&catalog().units[burn.kind]).metres() * m / 3.;
            let vent = Quat::from_rotation_y(-burn.pose.heading) * vec3(-2.6, 3.1, 0.);
            (
                Kind::Embers,
                floor(burn.pos) + Vec3::Y * (0.58 * m) + vent * scale,
            )
        };
        Some((
            Source {
                round,
                kind,
                id: burn.unit_id,
            },
            at,
        ))
    });
    wanted.extend(bursts.chain(rotorcraft).chain(fires).take(limit));
}

fn draw(
    mut commands: Commands,
    g: Res<Game>,
    library: Res<Library>,
    mut clock: ResMut<Time<EffectSimulation>>,
    mut wanted: Local<Vec<(Source, Vec3)>>,
    mut live: Query<(Entity, &Source, &mut Transform, &mut EffectSpawner)>,
) {
    // Hanabi advances its clock in First, before pause input in Update.
    if g.solo_paused() {
        clock.pause();
        clock.advance_by(std::time::Duration::ZERO);
    } else {
        clock.unpause();
    }
    sources(&g, &mut wanted);
    for (entity, source, mut transform, mut spawner) in &mut live {
        if let Some(i) = wanted.iter().position(|(candidate, _)| candidate == source) {
            transform.translation = wanted.swap_remove(i).1;
            // A zero timestep alone does not stop a newly ready one-shot
            // effect. Hold its very first burst until the game resumes.
            spawner.active = !clock.is_paused();
        } else {
            // This also drops the particles if a helicopter vanishes into fog.
            commands.entity(entity).despawn();
        }
    }
    for &(source, at) in wanted.iter() {
        // Pan, zoom and quality changes must never replay an old impact.
        if matches!(source.kind, Kind::Sparks | Kind::Debris)
            && !g
                .feedback
                .new
                .iter()
                .any(|report| report.id == source.id && report.impact.is_some())
        {
            continue;
        }
        let (handle, spawner) = &library.styles[&source.kind];
        let mut emitter = commands.spawn((
            source,
            spawner.with_active(!clock.is_paused()),
            ParticleEffect {
                handle: handle.clone(),
                prng_seed: Some(source.id),
            },
            Transform::from_translation(at),
        ));
        if matches!(source.kind, Kind::Dust | Kind::Snow) {
            emitter.insert(bevy_hanabi::EffectMaterial {
                images: vec![library.dust.clone()],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{CombatEvent, CombatUnit, Impact, ShellKind};
    use settings::Quality;

    fn helicopter() -> Unit {
        Unit {
            id: 7,
            kind: catalog().units.iter().position(|d| d.helicopter).unwrap(),
            landing_ticks: LANDING_TICKS * 3 / 4,
            hp: 10.,
            ..default()
        }
    }

    #[test]
    fn wash_only_belongs_to_a_visible_low_flying_rotorcraft() {
        let mut unit = helicopter();
        assert!(rotor_wash(&unit));
        unit.landing_ticks = 0;
        assert!(!rotor_wash(&unit));
        unit.landing_ticks = LANDING_TICKS;
        assert!(!rotor_wash(&unit));
        unit.landing_ticks /= 2;
        unit.hp = 0.;
        assert!(!rotor_wash(&unit));
    }

    fn close() -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = Quality::High;
        g.settings.reduced_flashes = false;
        g.zoom = g.zoom_for_width(440.);
        g.focus_point(g.map().zones[0].objective);
        g
    }

    #[test]
    fn wash_stops_on_loss_of_sight_or_replay_and_freezes_when_paused() {
        let mut g = close();
        let mut craft = helicopter();
        craft.pos = g.map().zones[0].objective;
        g.view.state.units = vec![craft];
        let mut app = App::new();
        app.init_resource::<Assets<EffectAsset>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Time<EffectSimulation>>()
            .insert_resource(g)
            .add_systems(Startup, prepare)
            .add_systems(Update, draw);
        let mut tick = |change: fn(&mut Game)| {
            change(&mut app.world_mut().resource_mut::<Game>());
            app.update();
            let world = app.world_mut();
            let clock = world.resource::<Time<EffectSimulation>>().is_paused();
            let live = world
                .query_filtered::<(Entity, &EffectSpawner), With<Source>>()
                .iter(world)
                .map(|(entity, spawner)| {
                    assert_ne!(spawner.active, clock);
                    entity
                })
                .collect::<Vec<_>>();
            (live, clock)
        };
        let active = tick(|_| {}).0;
        assert_eq!(active.len(), 1);
        assert_eq!(tick(|g| g.paused = true), (active, true));
        assert!(tick(|g| g.view.state.units.clear()).0.is_empty());
        assert_eq!(
            tick(|g| {
                g.paused = false;
                let mut u = helicopter();
                u.pos = g.map().zones[0].objective;
                g.view.state.units.push(u);
            })
            .0
            .len(),
            1
        );
        assert!(tick(|g| g.history.cursor = Some(0)).0.is_empty());
    }

    #[test]
    fn only_ground_detonations_and_known_armour_get_bursts() {
        let mut g = close();
        let pos = g.map().zones[0].objective;
        let tank = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|d| d.id == "sdf_bastion_mbt")
                .unwrap(),
            hp: 12.,
            pos,
            ..default()
        };
        let impact = |id, outcome, unit| CombatEvent {
            id,
            tick: 0,
            source: None,
            impact: Some(Impact { pos, unit, outcome }),
        };
        g.view.state.combat = vec![
            impact(1, Outcome::Penetration, None),
            impact(2, Outcome::Miss, Some(CombatUnit::from(&tank))),
            impact(3, Outcome::Penetration, Some(CombatUnit::from(&tank))),
            impact(
                4,
                Outcome::Detonation {
                    kind: ShellKind::Howitzer,
                    radius: 24,
                },
                None,
            ),
        ];
        g.feedback.update(&g.view.state, 0, 0.);
        let mut wanted = vec![];
        sources(&g, &mut wanted);
        assert_eq!(wanted.len(), 2);
        assert!(
            wanted
                .iter()
                .any(|(s, _)| s.id == 3 && s.kind == Kind::Sparks)
        );
        g.settings.reduced_flashes = true;
        sources(&g, &mut wanted);
        assert_eq!(wanted.len(), 1);
        assert!(wanted[0].0.kind == Kind::Debris);
        g.settings.quality = Quality::Low;
        sources(&g, &mut wanted);
        assert!(wanted.is_empty());
    }

    #[test]
    fn each_particle_style_builds_all_three_shaders_within_budget() {
        use Kind::*;
        for kind in [Dust, Snow, Embers, Fuel, Sparks, Debris] {
            let effect = effect(kind);
            assert!(effect.capacity() <= 96);
            bevy_hanabi::EffectShaderSources::generate(&effect, None, 0).unwrap();
        }
    }
}
