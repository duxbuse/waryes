//! A four-second tactical replay with a pause, seek and repeated passage.
//! The inspection camera is closer than the playable zoom limit.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[derive(Resource)]
struct Take {
    frame: i32,
    folder: PathBuf,
}

fn recording(g: &mut Game) {
    g.launch(Room::Practice);
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.sim = None;
    let unit = |id: u32, name: &str, x, z, heading| {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        Unit {
            id,
            kind,
            pos: [x, z],
            heading,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        }
    };
    for i in 0..=4 {
        let s = &mut g.view.state;
        let t = i as f32;
        s.phase = if i == 4 {
            Phase::Finished
        } else {
            Phase::Playing
        };
        s.tick = i * HZ;
        s.units = vec![
            unit(1, "sdf_trooper", ROAD_X - 45. + 2.6 * t, 11., 0.),
            unit(2, "sdf_scout_walker", ROAD_X - 50. + 6. * t, -12., 0.),
            unit(3, "sdf_horizon", ROAD_X - 1., -14., 0.25),
            unit(
                4,
                "sdf_falcon_gunship_at",
                ROAD_X + 4. - 4. * t,
                46.,
                std::f32::consts::PI,
            ),
        ];
        g.history(0.);
    }
    g.perform(Action::Replay);
    g.speed = 1;
    g.paused = true;
    g.zoom = g.zoom_for_width(86.);
    g.focus_point([ROAD_X - 20., 0.]);
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    recording(&mut app.world_mut().resource_mut::<Game>());
    app.insert_resource(Take { frame: -60, folder })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(Update, frame.before(refresh));
}

fn action(g: &mut Game, index: i32) {
    match index {
        1 | 61 | 76 => g.perform(Action::Pause),
        75 => {
            g.cursor = Some(crate::replay::track(g.size).min + vec2(166.5, 12.));
            g.perform(Action::Scrub);
        }
        _ => {}
    }
}

fn frame(
    mut g: ResMut<Game>,
    mut take: ResMut<Take>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let index = take.frame;
    take.frame += 1;
    action(&mut g, index);
    if (0..120).contains(&index) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(
                take.folder.join(format!("replay-{index:03}.png")),
            ));
    } else if index == 165 {
        exit.write(AppExit::Success);
    }
}

#[test]
fn replay_motion_scene_rewinds_and_repeats_the_approach() {
    let mut g = Game::default();
    recording(&mut g);
    for frame in 0..120 {
        action(&mut g, frame);
        g.history(1. / 30.);
        let tick = match frame {
            0..=60 => frame * 2,
            61..=74 => 120,
            _ => 60 + (frame - 75) * 2,
        } as u32;
        let t = tick as f32 / HZ as f32;
        assert_eq!(g.state().tick, tick);
        assert!((g.state().units[0].pos[0] - ROAD_X + 45. - 2.6 * t).abs() < 0.01);
        assert!((g.state().units[1].pos[0] - ROAD_X + 50. - 6. * t).abs() < 0.01);
    }
}
