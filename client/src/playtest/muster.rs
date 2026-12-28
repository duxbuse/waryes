//! Exercise the Armoury and both factions without writing the deck library.
use super::*;
use bevy::render::view::screenshot::ScreenshotCaptured;

const SHOTS: &[(&str, &[Edit])] = &[
    ("full", &[Edit::Select(0)]),
    ("focus", &[Edit::Focus]),
    ("empty", &[Edit::New]),
    ("first", &[Edit::Add]),
    ("inspect", &[Edit::Select(0), Edit::Inspect]),
    ("cards", &[Edit::Select(0), Edit::Card(0)]),
    ("weapons", &[Edit::Weapons]),
    ("enlarged", &[Edit::Enlarge]),
    ("transport", &[Edit::Build, Edit::Transport]),
    ("vanguard", &[Edit::Select(4)]),
];

#[derive(Resource)]
struct Capture {
    folder: PathBuf,
    start: Instant,
    stage: usize,
    frames: usize,
    pending: bool,
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    app.world_mut()
        .resource_mut::<Game>()
        .perform(Action::Editor);
    app.insert_resource(Capture {
        folder,
        start: Instant::now(),
        stage: 0,
        frames: 0,
        pending: false,
    })
    .add_systems(Update, step.after(refresh).before(controls::input));
}

fn arrange(game: &mut Game, edits: &[Edit]) {
    for &edit in edits {
        game.armoury.change(edit).unwrap();
    }
    // The separate muster-arrivals scene covers the drive and march.
    game.armoury.muster.settle();
}

fn step(
    mut game: ResMut<Game>,
    mut capture: ResMut<Capture>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let seconds = capture.start.elapsed().as_secs_f32();
    assert!(
        seconds < 600.,
        "Muster capture timed out at stage {}",
        capture.stage
    );
    let Some(&(name, edits)) = SHOTS.get(capture.stage) else {
        if !capture.pending {
            exit.write(AppExit::Success);
        }
        return;
    };
    game.cursor = None;
    if capture.frames == 0 {
        arrange(&mut game, edits);
    }
    capture.frames += 1;
    // Allow shaders to compile on the first view. Settle later views while
    // the previous screenshot is being read back, even on a software GPU.
    if capture.pending
        || capture.frames < 3
        || (capture.stage == 0 && (capture.frames < 13 || seconds < 3.5))
    {
        return;
    }
    let path = capture.folder.join(format!("{name}.png"));
    commands.spawn(Screenshot::primary_window()).observe(
        move |shot: On<ScreenshotCaptured>, mut capture: ResMut<Capture>| {
            save_to_disk(&path)(shot);
            assert!(fs::metadata(&path).is_ok_and(|file| file.len() > 0));
            capture.pending = false;
        },
    );
    capture.pending = true;
    capture.stage += 1;
    capture.frames = 0;
}

#[test]
fn muster_capture_stages_keep_the_live_draft_in_view() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    for &(name, edits) in SHOTS {
        arrange(&mut game, edits);
        let editor = &game.armoury;
        assert!(game.room == Room::Editor);
        assert!(editor.muster_area().area() > 0.);
        assert_eq!(editor.muster_focus().is_some(), name == "focus");
        assert_eq!(editor.faction(), usize::from(name == "vanguard"));
        let count = match name {
            "empty" => 0,
            "first" => 1,
            "vanguard" => catalog().starters[4].cards.len(),
            _ => catalog().starters[0].cards.len(),
        };
        assert_eq!(editor.muster.formations().len(), count);
        assert_eq!(
            editor.preview().is_some(),
            matches!(
                name,
                "inspect" | "cards" | "weapons" | "enlarged" | "transport"
            )
        );
    }
}
