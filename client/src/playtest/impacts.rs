//! Scripted exchanges and a lasting crater comparison using the field renderer.
use super::*;
use bevy::time::TimeUpdateStrategy;
use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
use std::time::Duration;

const FRAMES: i32 = 360;

#[derive(Resource)]
struct Take(i32);

pub(super) fn install(app: &mut App, folder: PathBuf, craters: bool) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings {
        edge: 0,
        fog: false,
        master: 75,
        effects: 85,
        ambience: 12,
        ..default()
    };
    g.sim = None;
    g.view.state.phase = Phase::Playing;
    let length = if craters { 110 } else { FRAMES };
    let mut movie = (!craters && std::env::var_os("ISLE_MOVIE").is_some()).then(|| {
        let file = fs::File::create(folder.join("impacts.s16")).unwrap();
        (
            std::io::BufWriter::new(file),
            audio::OfflineMixer::default(),
        )
    });

    app.insert_resource(Take(-60))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(
            Update,
            (move |mut g: ResMut<Game>, mut take: ResMut<Take>| {
                let frame = take.0.clamp(0, length - 1);
                if craters {
                    crater_stage(&mut g, frame);
                } else {
                    stage(&mut g, frame);
                }
                take.0 += 1;
            })
            .before(refresh),
        )
        .add_systems(
            Update,
            (move |g: Res<Game>,
                   take: Res<Take>,
                   mut commands: Commands,
                   panels: Query<&mut Visibility, With<Node>>,
                   mut exit: MessageWriter<AppExit>| {
                // Hide the tactical panels so the model and the flight are unobstructed.
                for mut panel in panels {
                    *panel = Visibility::Hidden;
                }
                let frame = take.0 - 1;
                if frame == length + 45 {
                    exit.write(AppExit::Success);
                }
                if !(0..length).contains(&frame) {
                    return;
                }
                if craters {
                    let name = match frame {
                        4 => "before",
                        28 => "blast",
                        84 => "after",
                        104 => "close",
                        _ => return,
                    };
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(folder.join(format!("craters-{name}.png"))));
                    return;
                }
                if let Some((file, mixer)) = &mut movie {
                    for sample in mixer.frame(&g).as_flattened() {
                        file.write_all(&sample.to_le_bytes()).unwrap();
                    }
                    if frame == FRAMES - 1 {
                        file.flush().unwrap();
                    }
                } else if !matches!(
                    frame,
                    14 | 23 | 77 | 81 | 132 | 162 | 207 | 215 | 260 | 269 | 337 | 353
                ) {
                    return;
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("motion-{frame:03}.png"))));
            })
            .after(hud::paint),
        );
}

fn stage(g: &mut Game, frame: i32) {
    let cut = frame / 60;
    let local = frame % 60;
    let t = local as f32 / 60.;
    // Distinct model IDs per cut prevent cached poses interpolating between scenes.
    let first = 1 + cut as u32 * 2;
    let (left, right, half_span, yaw) = match cut {
        0 => ("sdf_bastion_mbt", "vanguard_hunter_tank", 24., -0.24),
        1 => ("sdf_bastion_mbt", "vanguard_hunter_tank", 20., 0.29),
        2 => ("sdf_bastion_mbt", "vanguard_hunter_tank_laser", 22., -0.16),
        3 => ("sdf_bastion_mbt", "vanguard_missile_tank", 33., 0.18),
        4 => ("sdf_tremor_cannon", "vanguard_hunter_tank", 38., -0.09),
        _ => ("sdf_cloudguard", "vanguard_raven_hunter", 40., -0.1),
    };
    g.yaw = yaw;
    g.zoom = g.zoom_for_width(half_span * (2.95 - 0.25 * t));
    let centre = match cut {
        0 | 3 => [-3480., 812.],
        4 | 5 => [-5000., -4000.],
        _ => [ROAD_X, 0.],
    };
    // Leave room beyond the target for the overshoot and the attempted turn.
    match cut {
        3 => {
            g.zoom = g.zoom_for_width(158. - 8. * t);
            g.focus_point([centre[0] - 29., centre[1] + 6.]);
        }
        5 => {
            g.zoom = g.zoom_for_width(180. - 10. * t);
            g.focus_point([centre[0] + 26., centre[1] + 9.]);
        }
        _ => g.focus_point(centre),
    }
    let state = &mut g.view.state;
    // Record from the firing side so incoming fire alerts do not mask the shot.
    let gun = usize::from(matches!(cut, 2 | 3));
    let place = |side: usize, name: &str, x: f32, z: f32| {
        let team = usize::from(side != gun);
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        Unit {
            id: first + team as u32,
            kind,
            team,
            owner: team,
            pos: [centre[0] + x, centre[1] + z],
            heading: side as f32 * std::f32::consts::PI,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        }
    };
    state.units.clear();
    state.units.push(place(0, left, -half_span, 0.));
    // Let the helicopter cross the line of fire during the missile's flight.
    let victim = if cut == 5 {
        place(1, right, half_span + 8. - 22. * t, 26.)
    } else {
        place(1, right, half_span, 0.)
    };
    state.units.push(victim);
    state.tick = 300 * HZ + frame as u32 * 2;
    state.combat.clear();
    let burst = cut == 0 && (15..=36).contains(&local) && local % 3 == 0;
    let second_laser = cut == 2 && local == 42;
    if local != 12 && !burst && !second_laser {
        return;
    }
    let victim = &state.units[1 - gun];
    state.combat.push(CombatEvent {
        id: frame as u32 + 1,
        tick: state.tick,
        source: Some(Launch::new(
            CombatUnit::from(&state.units[gun]),
            usize::from(cut == 0),
        )),
        impact: Some(Impact {
            pos: victim.pos,
            unit: Some(CombatUnit::from(victim)),
            outcome: if cut == 1 || second_laser {
                Outcome::Glance
            } else {
                Outcome::Miss
            },
        }),
    });
}

#[test]
fn misses_and_glances_frame_the_correct_weapons_and_targets() {
    use Outcome::{Glance, Miss};
    use audio::Sound::*;
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    for (i, (sound, result)) in [
        (Hull, Miss),
        (Cannon, Glance),
        (Lance, Miss),
        (Launcher, Miss),
        (Artillery, Miss),
        (Missile, Miss),
    ]
    .into_iter()
    .enumerate()
    {
        stage(&mut g, i as i32 * 60 + 12);
        let event = g
            .state()
            .combat
            .first()
            .expect("shot at 0.4 seconds into each take");
        let source = event.source.unwrap();
        let hit = event.impact.unwrap();
        assert_eq!(hit.outcome, result);
        assert_eq!(source.unit.owner, 0);
        assert_eq!(hit.unit.unwrap().owner, 1);
        let weapon = &catalog().units[source.unit.kind].weapons[source.slot];
        assert_eq!(audio::family(&weapon.id), Some(sound));
        assert_eq!(hit.unit.unwrap().airborne, sound == Missile);
        for u in &g.state().units {
            assert!(g.field_rect().contains(field::unit_anchor(&g, u, u.pos)));
            assert!(u.airborne() || g.map().walkable(u.pos), "{i} {:?}", u.pos);
        }
    }
}

fn crater_stage(g: &mut Game, frame: i32) {
    let centre = [-3480., 812.];
    g.yaw = -0.14;
    g.zoom = g.zoom_for_width(if frame >= 90 { 46. } else { 94. });
    g.focus_point(centre);
    let state = &mut g.view.state;
    state.tick = 300 * HZ + frame as u32 * 2;
    // Let the real effects finish, then skip a quiet minute for the final stills.
    if frame >= 75 {
        state.tick += 60 * HZ;
    }
    state.units.clear();
    state.combat.clear();
    let mut holes = vec![];
    // Stagger the three launches to land together. The tank remains in frame for scale.
    for (id, name, when, x, z, tx, tz) in [
        (1, "sdf_tremor_cannon", 12, 475., 22., 21., -8.),
        (2, "sdf_vortex_missile", 13, 448., -24., 2., 9.),
        (3, "sdf_bastion_mbt", 22, -42., -8., -18., -8.),
    ] {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let gun = Unit {
            id,
            kind,
            pos: [centre[0] + x, centre[1] + z],
            heading: vec2(tx - x, tz - z).to_angle(),
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        };
        if frame >= 28
            && let Some(radius) = catalog().units[kind].weapons[0].terrain_destruction
        {
            holes.push(maps::Crater {
                pos: [centre[0] + tx, centre[1] + tz],
                radius,
            });
        }
        if frame == when {
            state.combat.push(CombatEvent {
                id,
                tick: state.tick,
                source: Some(Launch::new(CombatUnit::from(&gun), 0)),
                impact: Some(Impact {
                    pos: [centre[0] + tx, centre[1] + tz],
                    unit: None,
                    outcome: Outcome::Miss,
                }),
            });
        }
        state.units.push(gun);
    }
    state.terrain = holes.into();
}

#[test]
fn crater_salvo_reaches_visible_land_and_outlasts_the_blast() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.sim = None;
    g.view.state.phase = Phase::Playing;
    let mut hits = Vec::new();
    for frame in 0..=84 {
        crater_stage(&mut g, frame);
        g.history(1. / 30.);
        g.feedback.update(&g.view.state, 0, 1. / 30.);
        if frame == 28 {
            assert_eq!(g.feedback.active.len(), 3);
            for shot in &g.feedback.active {
                assert!((0.0..0.1).contains(&shot.impact_age()));
            }
        }
        for event in &g.state().combat {
            let hit = event.impact.unwrap();
            let source = event.source.unwrap();
            let gun = &catalog().units[source.unit.kind].weapons[source.slot];
            assert!(gun.ground && hit.unit.is_none() && hit.outcome == Outcome::Miss);
            assert!(g.map().walkable(hit.pos), "{:?}", hit.pos);
            assert!(g.field_rect().contains(g.project(hit.pos)));
            hits.push((event.tick, audio::family(&gun.id).unwrap()));
        }
    }
    assert_eq!(g.state().terrain.craters().len(), 2);
    assert_eq!(hits.len(), 3);
    assert!(hits.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(hits[0].1, audio::Sound::Artillery);
    assert_eq!(hits[1].1, audio::Sound::Missile);
    assert_eq!(hits[2].1, audio::Sound::Cannon);
    assert!(g.state().tick > hits[2].0 + 45 * HZ);
    assert!(g.feedback.active.is_empty());
}
