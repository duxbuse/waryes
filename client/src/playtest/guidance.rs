//! Walk one filtered starter through the opening, then stage a secured flag.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

const STAGES: [&str; 8] = [
    "select",
    "find",
    "move",
    "advance",
    "unload",
    "capture",
    "reinforce",
    "late",
];

fn setup(g: &mut Game) {
    g.board = 0;
    g.armoury.selected = 0;
    g.launch(Room::Practice);
    g.settings.edge = 0;
    g.perform(Action::Starter);
    g.sim = None;
}

fn stage(g: &mut Game, n: usize) {
    match n {
        0 => g.deployment_view(),
        1 => {
            let cmd = hud::layout(g)
                .into_iter()
                .find(|item| {
                    hud::panel_at(g, item.rect.center())
                        && matches!(item.action, Some(Action::Select(_)))
                })
                .expect("command unit shortcut");
            g.perform(cmd.action.unwrap());
        }
        2 => {
            let flag = hud::layout(g)
                .into_iter()
                .find(|item| matches!(item.action, Some(Action::Focus(_))))
                .expect("offscreen flag shortcut");
            g.perform(flag.action.unwrap());
        }
        3..=7 => {
            let zone = g
                .map()
                .zones
                .iter()
                .position(|z| g.field_rect().contains(g.project(z.pos)))
                .expect("visible flag");
            let pos = g.map().zones[zone].pos;
            let id = g.selected[0];
            if n == 3 {
                g.view.state.phase = Phase::Playing;
                g.view
                    .state
                    .units
                    .iter_mut()
                    .find(|u| u.id == id)
                    .unwrap()
                    .orders = vec![Command::Move(pos)];
                g.perform(Action::Advance);
                return;
            }
            g.stop_advance();
            let s = &mut g.view.state;
            s.tick = 6 * 60 * HZ;
            if n == 4 {
                let unit = s.units.iter_mut().find(|u| u.id == id).unwrap();
                unit.pos = pos;
                unit.orders.clear();
            } else if n == 5 {
                let squad = s.units.iter_mut().find(|u| u.mounted == Some(id)).unwrap();
                squad.mounted = None;
                squad.pos = [pos[0] + 120., pos[1]];
                let squad_id = squad.id;
                s.zones[zone].capturing = Some(0);
                s.zones[zone].progress = 0.5;
                g.selected = vec![squad_id];
            } else {
                s.zones[zone].owner = Some(0);
                s.zones[zone].capturing = None;
                s.zones[zone].progress = 1.;
                if n == 7 {
                    s.tick = s.regulation() - 45 * HZ;
                    s.scores = [1215, 1221];
                    s.zones[5].owner = Some(0);
                    s.zones[4].owner = Some(1);
                }
            }
            let s = &mut g.view.state;
            s.credits[0] = 600;
            g.displayed.clear();
            g.zoom = g.zoom_for_width(6000.);
            g.focus_point(pos);
        }
        _ => unreachable!(),
    }
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    setup(&mut app.world_mut().resource_mut::<Game>());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 30.,
    )))
    .add_systems(
        Update,
        (move |mut g: ResMut<Game>,
               mut frame: Local<usize>,
               mut commands: Commands,
               mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            g.cursor = None;
            let n = (*frame - 1) / 60;
            if n >= STAGES.len() {
                exit.write(AppExit::Success);
            } else if *frame % 60 == 1 {
                stage(&mut g, n);
            } else if *frame % 60 == 35 {
                let name = STAGES[n];
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("{name}.png"))));
            }
        })
        .after(refresh)
        .before(controls::input),
    );
}

#[test]
fn guidance_stages_find_the_actual_buttons() {
    let mut g = Game::default();
    setup(&mut g);
    for n in 0..STAGES.len() {
        stage(&mut g, n);
    }
}
