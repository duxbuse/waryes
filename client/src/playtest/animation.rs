//! Scripted model motion at 30 fps. The closer inspection
//! camera is for measuring body and barrel movement only.
use super::*;
use bevy::time::TimeUpdateStrategy;
use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
use std::time::Duration;

#[derive(Resource)]
struct Take {
    warmup: Instant,
    frame: i32,
    aftermath: bool,
    folder: PathBuf,
}

pub(super) fn install(app: &mut App, folder: PathBuf, aftermath: bool) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.settings.reduced_flashes = false;
    g.sim = None;
    g.view.state.phase = Phase::Playing;
    g.zoom = g.zoom_for_width(104.);
    g.focus_point([ROAD_X, 0.]);
    app.insert_resource(Take {
        warmup: Instant::now(),
        frame: -60,
        folder,
        aftermath,
    })
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 30.,
    )))
    .add_systems(Update, frame.before(refresh))
    .add_systems(
        Update,
        (|mut g: ResMut<Game>| resolve_contacts(&mut g, 0.6))
            .after(present_combat)
            .before(fog::draw),
    );
    if aftermath {
        app.add_systems(Update, record.after(present_combat));
    }
}

const AFTERMATH_FRAMES: i32 = 180;
const LAUNCH: i32 = 53;

// These two scripted scenes supply the outcome at launch. Apply it only
// when the renderer reports contact to the mixer, including instant beams.
pub(super) fn resolve_contacts(g: &mut Game, remaining_hp: f32) {
    let state = &mut g.view.state;
    for hit in g.feedback.new.iter().filter_map(|e| e.impact) {
        let Some(target) = hit.unit else { continue };
        match hit.outcome {
            Outcome::Destroyed => {
                if let Some(i) = state.units.iter().position(|u| u.id == target.id) {
                    let unit = state.units.remove(i);
                    stage_wreck(state, &unit);
                }
            }
            Outcome::Penetration => {
                if let Some(u) = state.units.iter_mut().find(|u| u.id == target.id) {
                    u.hp *= remaining_hp;
                }
            }
            _ => {}
        }
    }
}

fn record(
    g: Res<Game>,
    take: Res<Take>,
    mut mix: Local<audio::OfflineMixer>,
    mut output: Local<Option<std::io::BufWriter<fs::File>>>,
) {
    // The frame system has already incremented the counter.
    if (1..=AFTERMATH_FRAMES).contains(&take.frame) {
        let file = output.get_or_insert_with(|| {
            std::io::BufWriter::new(fs::File::create(take.folder.join("aftermath.s16")).unwrap())
        });
        for sample in mix.frame(&g).as_flattened() {
            file.write_all(&sample.to_le_bytes()).unwrap();
        }
        if take.frame == AFTERMATH_FRAMES {
            file.flush().unwrap();
        }
    }
}

fn frame(
    mut g: ResMut<Game>,
    mut take: ResMut<Take>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let index = take.frame;
    // The shadow pass can finish compiling before the colour pass. Allow
    // wall time as well as simulation ticks before saving the first frame.
    // While waiting, hold the pose clock as well as the simulation tick.
    g.paused = index == -1 && take.warmup.elapsed() < Duration::from_secs(4);
    if !g.paused {
        take.frame += 1;
    }
    let length = if take.aftermath {
        AFTERMATH_FRAMES
    } else {
        120
    };
    if index >= length {
        if index == length + 45 {
            exit.write(AppExit::Success);
        }
        return;
    }
    stage(&mut g.view.state, index, take.aftermath);
    if index >= 0 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(
                take.folder.join(format!("motion-{index:03}.png")),
            ));
    }
}

fn stage(s: &mut State, index: i32, aftermath: bool) {
    let t = index.max(0) as f32 / 30.;
    s.tick = HZ + (index.max(0) as u32) * 2;
    let unit = |id, profile: &str, x, z, heading| {
        let kind = catalog()
            .units
            .iter()
            .position(|entry| entry.id == profile)
            .unwrap();
        let team = usize::from(id == 2);
        Unit {
            id,
            kind,
            team,
            owner: team,
            pos: [ROAD_X + x, z],
            heading,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        }
    };
    let turn = (t * 0.62).min(1.5);
    let mut gun = unit(
        1,
        "sdf_bastion_mbt",
        -34. + 16. * turn.sin(),
        -5. + 16. * (1. - turn.cos()),
        turn,
    );
    if index >= 14 && (!aftermath || index <= LAUNCH) {
        gun.orders.push(Command::Attack(2));
    }
    let mut target = unit(
        2,
        "vanguard_hunter_tank",
        33. - 3. * t,
        -8.,
        std::f32::consts::PI,
    );
    if index > LAUNCH {
        // Scripted motion rebuilds the actors each frame. Carry forward
        // the target's actual health, including its absence after a kill.
        target.hp = s
            .units
            .iter()
            .find(|u| u.id == target.id)
            .map_or(0., |u| u.hp);
    }
    s.units = vec![
        gun,
        target,
        unit(3, "sdf_trooper", -38. + 2.6 * t, 22.5, 0.),
        unit(4, "sdf_scout_walker", -36. + 6. * t, -21., 0.),
        unit(
            5,
            "sdf_falcon_gunship_at",
            31. - 6. * t,
            56.,
            std::f32::consts::PI,
        ),
    ];
    s.combat.clear();
    if index == LAUNCH {
        s.combat.push(CombatEvent {
            id: 1,
            tick: s.tick,
            source: Some(Launch::new(CombatUnit::from(&s.units[0]), 0)),
            impact: Some(Impact {
                pos: s.units[1].pos,
                unit: Some(CombatUnit::from(&s.units[1])),
                outcome: if aftermath {
                    Outcome::Destroyed
                } else {
                    Outcome::Penetration
                },
            }),
        });
    }
    if !s.units[1].alive() {
        s.units.remove(1);
    }
}

#[test]
fn staged_hunter_takes_damage_on_the_fourth_frame_after_launch() {
    for aftermath in [false, true] {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        for frame in 52..=62 {
            stage(&mut g.view.state, frame, aftermath);
            g.feedback.update(&g.view.state, 0, 1. / 30.);
            resolve_contacts(&mut g, 0.6);
            let target = g.view.state.units.iter().find(|u| u.id == 2);
            assert_eq!(target.is_none(), aftermath && frame >= 57, "frame {frame}");
            assert_eq!(g.view.state.wrecks.len(), usize::from(target.is_none()));
            if let Some(u) = target {
                let hp = catalog().units[u.kind].hp;
                assert_eq!(
                    u.hp,
                    if frame < 57 { hp } else { hp * 0.6 },
                    "frame {frame}"
                );
            }
            assert_eq!(
                g.feedback.new.iter().any(|e| e.impact.is_some()),
                frame == 57
            );
        }
    }
}

#[test]
fn offline_capture_follows_the_visible_scene_without_a_device() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.settings = Settings::default();
    g.zoom = g.zoom_for_width(300.);
    let mut mix = audio::OfflineMixer::default();
    let frames = mix.frame(&g);
    assert_eq!(frames.len(), 1600);
    assert!(frames.iter().flatten().any(|x| *x != 0));
    g.settings.master = 0;
    assert!(mix.frame(&g).iter().flatten().all(|x| *x == 0));
}
