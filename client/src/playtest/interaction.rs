//! Exercise the production pointer path without moving the desktop pointer.
use super::*;

#[derive(Resource)]
struct Sequence {
    folder: PathBuf,
    stage: usize,
    frames: usize,
    since: Instant,
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    app.insert_resource(Sequence {
        folder,
        stage: 0,
        frames: 0,
        since: Instant::now(),
    })
    .add_systems(Update, step.after(refresh).before(controls::input));
}

fn step(
    mut g: ResMut<Game>,
    mut sequence: ResMut<Sequence>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    use MouseButton::Left;
    let target = |g: &Game, action| {
        hud::layout(g)
            .into_iter()
            .find(|i| i.action == Some(action))
            .expect("interaction control")
            .rect
            .center()
    };
    let name = match sequence.stage {
        0 => {
            g.cursor = Some(target(&g, Action::Setup));
            "hover"
        }
        1 => {
            g.cursor = Some(target(&g, Action::Setup));
            mouse.press(Left);
            "press"
        }
        2 => {
            g.cursor = Some(g.size * vec2(0.9, 0.4));
            mouse.release(Left);
            assert!(g.room == Room::Home);
            "cancel"
        }
        3 => {
            if sequence.frames == 0 {
                g.launch(Room::Practice);
                g.perform(Action::Roster);
            }
            g.cursor = Some(target(&g, Action::Card(g.cards()[0])));
            assert!(g.buying.is_none() && g.selected.is_empty());
            "roster-hover"
        }
        4 => {
            if sequence.frames == 0 {
                g.cursor = Some(target(&g, Action::Card(g.cards()[0])));
                mouse.press(Left);
            } else {
                mouse.release(Left);
                g.cursor = None;
                assert!(g.buying.is_some());
            }
            "selected"
        }
        _ => {
            if sequence.since.elapsed().as_secs_f32() > 0.6 {
                exit.write(AppExit::Success);
            }
            return;
        }
    };
    sequence.frames += 1;
    let wait = if matches!(sequence.stage, 0 | 3 | 4) {
        1.8
    } else {
        0.35
    };
    if sequence.frames >= 5 && sequence.since.elapsed().as_secs_f32() >= wait {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(sequence.folder.join(format!("{name}.png"))));
        sequence.stage += 1;
        sequence.frames = 0;
        sequence.since = Instant::now();
    }
}
