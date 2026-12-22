//! Frozen, filtered starter units. Exercise the real toolbar and hover path.
use super::*;

#[derive(Resource)]
struct Capture {
    ids: [u32; 3],
    folder: PathBuf,
    stage: usize,
    since: Instant,
    frames: usize,
}

fn prepare(g: &mut Game) -> [u32; 3] {
    g.armoury.selected = 0;
    g.board = 0;
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    g.launch_test_plane();
    g.perform(Action::Command(Command::Unload));
    g.sim = None;
    g.settings.edge = 0;
    g.notice_time = 0.;
    g.order_feedback = default();
    let ids = ["TNK", "INF", "AIR"].map(|category| {
        g.state()
            .units
            .iter()
            .find(|u| {
                u.owner == g.team()
                    && u.present()
                    && catalog().units[u.kind].category == category
                    && (category != "INF" || g.eligible_command(u.id, Command::DigIn))
                    && (category != "AIR" || g.eligible_command(u.id, Command::Evacuate))
            })
            .expect("starter unit")
            .id
    });
    let center = g.unit(ids[0]).unwrap().pos;
    g.view.state.units.retain(|u| ids.contains(&u.id));
    for u in &mut g.view.state.units {
        let n = ids.iter().position(|&id| id == u.id).unwrap();
        u.pos = [
            center[0] + 98. * (n as f32 - 1.),
            center[1] + 27. * n as f32,
        ];
    }
    g.zoom = g.zoom_for_width(540.);
    g.focus_point(center);
    ids
}

fn arrange(g: &mut Game, ids: [u32; 3], stage: usize) {
    g.selected = ids[..=stage].to_vec();
    let button = |command| {
        hud::layout(g)
            .into_iter()
            .find(|item| item.action == Some(Action::Command(command)))
            .unwrap_or_else(|| panic!("missing {command:?} control at stage {stage}"))
            .rect
            .center()
    };
    g.cursor = Some(match stage {
        0 => hud::layout(g)
            .into_iter()
            .find(|item| item.action.is_none() && item.caption().0 == "Unload")
            .expect("a tank has no cargo to unload")
            .rect
            .center(),
        1 => button(Command::DigIn),
        _ => button(Command::Evacuate),
    });
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let ids = prepare(&mut app.world_mut().resource_mut::<Game>());
    app.insert_resource(Capture {
        ids,
        folder,
        stage: 0,
        since: Instant::now(),
        frames: 0,
    })
    .add_systems(Update, step.after(refresh).before(controls::input));
}

fn step(
    mut g: ResMut<Game>,
    mut capture: ResMut<Capture>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let elapsed = capture.since.elapsed().as_secs_f32();
    let Some(name) = ["disabled", "mixed", "air"].get(capture.stage) else {
        if elapsed > 0.6 {
            exit.write(AppExit::Success);
        }
        return;
    };
    arrange(&mut g, capture.ids, capture.stage);
    capture.frames += 1;
    if capture.frames >= 5 && elapsed >= if capture.stage == 0 { 2. } else { 0.5 } {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(capture.folder.join(format!("{name}.png"))));
        capture.stage += 1;
        capture.since = Instant::now();
        capture.frames = 0;
    }
}

#[test]
fn eligibility_capture_uses_live_toolbar_controls() {
    let mut g = Game::default();
    let ids = prepare(&mut g);
    for (stage, expected) in [None, Some(Command::DigIn), Some(Command::Evacuate)]
        .into_iter()
        .enumerate()
    {
        arrange(&mut g, ids, stage);
        assert!(hud::hit(&g, g.cursor.unwrap()) == expected.map(Action::Command));
    }
}
