//! Staged three-tank drill. From the first input onwards, the normal fixed
//! simulation, input dispatch, movement, presentation and sound run the scene.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

const LENGTH: i32 = 624;
#[derive(Resource)]
struct Drill {
    ids: [u32; 3],
    frame: i32,
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let sequence = stage(&mut app.world_mut().resource_mut::<Game>());
    let mut sound = std::io::BufWriter::new(fs::File::create(folder.join("line.s16")).unwrap());
    let mut mixer = audio::OfflineMixer::default();
    app.insert_resource(sequence)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(Update, drive.after(refresh).before(controls::input))
        .add_systems(
            Update,
            (move |g: Res<Game>,
                   drill: Res<Drill>,
                   mut commands: Commands,
                   mut exit: MessageWriter<AppExit>| {
                let i = drill.frame - 1;
                if (0..LENGTH).contains(&i) {
                    if i == 50 {
                        assert_eq!(g.unit(drill.ids[1]).unwrap().orders.len(), 2);
                    }
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(folder.join(format!("line-{i:03}.png"))));
                    for sample in mixer.frame(&g).as_flattened() {
                        sound.write_all(&sample.to_le_bytes()).unwrap();
                    }
                } else if i == LENGTH + 45 {
                    sound.flush().unwrap();
                    exit.write(AppExit::Success);
                }
            })
            .after(present_combat),
        );
}

fn stage(g: &mut Game) -> Drill {
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.launch(Room::Practice);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    let data = &catalog().units[kind];
    let s = g.sim.as_mut().unwrap();
    s.phase = Phase::Playing;
    let ids = [-33., 0., 33.].map(|z| {
        let id = s.next_id;
        s.next_id += 1;
        s.units.push(Unit {
            id,
            kind,
            pos: [ROAD_X - 85., z],
            hp: data.hp,
            morale: 100.,
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; data.weapons.len()],
            ..default()
        });
        id
    });
    g.sync();
    g.zoom = g.zoom_for_width(240.);
    g.focus_point([ROAD_X, 0.]);
    g.selected = ids.to_vec();
    g.paused = true;
    Drill { ids, frame: -60 }
}

fn drive(
    mut g: ResMut<Game>,
    mut drill: ResMut<Drill>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    use MouseButton::Right;
    let frame = drill.frame;
    drill.frame += 1;
    let line = |x, t: f32| [x, 39. - 78. * t];
    let point = match frame {
        9..=27 => Some(line(ROAD_X + 35., (frame - 9) as f32 / 18.)),
        49..=50 => Some([ROAD_X + 85., -14.]),
        // Wait for the two off-road tanks to brake at the forward line.
        351..=369 => Some(line(ROAD_X - 47., (frame - 351) as f32 / 18.)),
        _ => None,
    };
    g.cursor = point.map(|p| g.project(p));
    match frame {
        0 => g.paused = false,
        9 => mouse.press(Right),
        27 | 50 | 369 => mouse.release(Right),
        44 => g.perform(Action::Select(drill.ids[1])),
        49 => {
            keys.press(KeyCode::ShiftLeft);
            mouse.press(Right);
        }
        51 => keys.release(KeyCode::ShiftLeft),
        347 => g.selected = drill.ids.to_vec(),
        351 => {
            keys.press(KeyCode::KeyR);
            mouse.press(Right);
        }
        370 => keys.release(KeyCode::KeyR),
        _ => {}
    }
}

#[test]
fn drill_commits_the_preview_and_queues_a_single_tank_before_reversing() {
    use bevy::{
        clipboard::Clipboard,
        input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    };
    let mut g = Game::default();
    let mut drill = stage(&mut g);
    let ids = drill.ids;
    drill.frame = 0;
    let mut app = App::new();
    app.insert_resource(g)
        .insert_resource(drill)
        .init_resource::<Time>()
        .init_resource::<UiScale>()
        .init_resource::<Clipboard>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Update, (drive, controls::input).chain());
    for frame in 0..LENGTH {
        let world = app.world_mut();
        world.resource_mut::<ButtonInput<MouseButton>>().clear();
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        let mut g = world.resource_mut::<Game>();
        g.order_feedback.advance(1. / 30.);
        for _ in 0..2 {
            g.sim.as_mut().unwrap().step();
        }
        g.sync_frame();
        app.update();
        let g = app.world().resource::<Game>();
        let [a, b, c] = ids.map(|id| g.unit(id).unwrap());
        assert!(
            a.pos[1] < b.pos[1] && b.pos[1] < c.pos[1],
            "flanks crossed at {frame}"
        );
        match frame {
            26 => assert_eq!(g.formation_preview().len(), 3),
            27 => assert!(matches!(a.orders.first(), Some(Command::Move(_)))),
            50 => assert_eq!([a, b, c].map(|u| u.orders.len()), [1, 2, 1]),
            346 => assert!(
                a.pos[0] > ROAD_X + 30. && b.pos[0] > a.pos[0],
                "{:?}, {:?}",
                a.pos,
                b.pos
            ),
            369 => assert!(matches!(a.orders.first(), Some(Command::Reverse(_)))),
            623 => assert!(a.pos[0] < ROAD_X - 15. && a.heading.cos() > 0.9),
            _ => {}
        }
    }
}
