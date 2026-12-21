//! Two ordinary movement orders on a straight road. The camera follows
//! the lead vehicle and the simulation resolves the faster scout's route.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

// At 1× the 300 m scout trip takes just over seven seconds.
const FRAMES: i32 = 225;
const TICKS_PER_FRAME: u32 = HZ / 30;

fn column() -> State {
    let mut state = State::default();
    for seat in 0..2 {
        assert!(state.apply(seat, Order::Ready));
    }
    for (id, name, start, end) in [
        (1, "vanguard_scout_skimmer", ROAD_X - 180., ROAD_X + 120.),
        (2, "sdf_bastion_mbt", ROAD_X - 130., ROAD_X + 220.),
    ] {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let data = &catalog().units[kind];
        state.units.push(Unit {
            id,
            kind,
            hp: data.hp,
            morale: 100.,
            pos: [start, 0.],
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; data.weapons.len()],
            ..default()
        });
        assert!(state.apply(
            0,
            Order::Command {
                ids: vec![id],
                action: Command::Move([end, 0.]),
                queue: false
            }
        ));
    }
    state.next_id = 3;
    state
}

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.opening_view = false;
    g.guidance_dismissed = true;
    g.sim = None;
    g.zoom = g.zoom_for_width(240.);
    let mut state = column();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 30.,
    )))
    .add_systems(
        Update,
        (move |mut g: ResMut<Game>,
               mut index: Local<i32>,
               mut commands: Commands,
               mut exit: MessageWriter<AppExit>| {
            let f = *index - 50;
            *index += 1;
            if f > 0 && f < FRAMES {
                for _ in 0..TICKS_PER_FRAME {
                    state.step();
                }
            }
            g.view.state = state.for_seat(0);
            g.focus_point(state.units[1].pos);
            if (0..FRAMES).contains(&f) {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("pass-{f:03}.png"))));
            } else if f == FRAMES + 35 {
                exit.write(AppExit::Success);
            }
        })
        .before(refresh),
    );
}

#[test]
fn staged_pass_draws_two_non_overlapping_vehicles() {
    let mut s = column();
    let mut closest = f32::MAX;
    for _ in 0..(FRAMES as u32 - 1) * TICKS_PER_FRAME {
        s.step();
        let gap = Vec2::from(s.units[0].pos).distance(s.units[1].pos.into());
        closest = closest.min(gap);
    }
    assert!(s.units[0].orders.is_empty());
    assert!(s.units[0].pos[0] > s.units[1].pos[0] && closest > 7.);
}
