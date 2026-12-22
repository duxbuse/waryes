//! Five separate orders followed by an ambush on the west approach.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[derive(Resource)]
struct Frame(i32);

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.board = 1;
    g.launch(Room::Practice);
    g.settings = Settings {
        edge: 0,
        fog: false,
        ..default()
    };
    g.sim = None;
    g.guidance_dismissed = true;
    g.opening_view = false;
    let mut s = State::default();
    assert!(s.apply(
        0,
        Order::Setup {
            map: 1,
            difficulty: 1
        }
    ));
    assert!(s.apply(0, Order::Ready) && s.apply(1, Order::Ready));
    s.zones[0].owner = Some(0);
    s.zones[6].owner = Some(0);
    s.enable_combat_feedback();
    let stop = &isle_rules::freight_line(1, 0).unwrap().stops[1];
    let ready = s.for_seat(0);
    let mut partial = None;
    for card in [0, 3, 0, 4, 0] {
        assert!(s.apply(
            0,
            Order::RailTo {
                station: 1,
                batch: vec![Reinforcement {
                    card,
                    pos: stop.exit,
                    gate: None,
                    movement: Travel::Fast
                }]
            }
        ));
        if s.trains[0].cargo.len() == 3 {
            partial = Some(s.for_seat(0));
        }
    }
    g.view.state = ready.clone();
    let movie = std::env::var_os("ISLE_MOVIE").is_some();
    app.insert_resource(Frame(-170))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(
            Update,
            (move |mut g: ResMut<Game>, mut frame: ResMut<Frame>| {
                let f = frame.0;
                match f {
                    -50 => g.perform(Action::Station(1)),
                    -30 => {
                        g.perform(Action::Card(0));
                        g.perform(Action::Roster);
                    }
                    8 => {
                        g.clear_task();
                        assert!(s.apply(0, Order::SendTrain));
                    }
                    _ => {}
                }
                if f < 20 {
                    g.zoom = g.zoom_for_width(16000.);
                    g.focus_point([-3900., -4400.]);
                } else {
                    if f == 20 {
                        g.perform(Action::Clear);
                        while s.tick < 10 * HZ {
                            s.step();
                        }
                        ambush(&mut s);
                    }
                    if !s.trains[0].derailed() {
                        for _ in 0..HZ / 30 {
                            s.step();
                        }
                    }
                    let [x, z] = isle_rules::freight_line(1, 0)
                        .unwrap()
                        .pose(s.trains[0].metres)
                        .0;
                    g.zoom = g.zoom_for_width(198.);
                    g.focus_point([x - if s.trains[0].derailed() { 18. } else { 45. }, z]);
                }
                g.view.state = match f {
                    ..=-9 => ready.clone(),
                    -8..=-1 => partial.clone().unwrap(),
                    _ => s.for_seat(0),
                };
                frame.0 += 1;
            })
            .before(refresh),
        )
        .add_systems(
            Update,
            (move |mut g: ResMut<Game>,
                   frame: Res<Frame>,
                   mut commands: Commands,
                   mut exit: MessageWriter<AppExit>| {
                let f = frame.0 - 1;
                g.cursor = (-30..8)
                    .contains(&f)
                    .then(|| g.project(g.map().zones[6].pos));
                if f == 4 {
                    g.cursor = hud::layout(&g)
                        .iter()
                        .find(|item| item.action == Some(Action::SendTrain))
                        .map(|item| item.rect.center());
                }
                if matches!(f, -55 | -38 | -10 | -3 | 0 | 4 | 16 | 42 | 100 | 180 | 295)
                    || movie && (20..215).contains(&f)
                {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(folder.join(format!("freight-{f:03}.png"))));
                }
                if f == 325 {
                    exit.write(AppExit::Success);
                }
            })
            .after(refresh)
            .before(hud::paint),
        );
}

fn ambush(s: &mut State) {
    let [x, z] = s.units[0].pos;
    let kind = s.decks[1].cards[2].unit;
    let tank = &catalog().units[kind];
    for n in 0..6 {
        let pos = s
            .map()
            .nearby_ground([x + 160. + n as f32 * 34., z + 18.])
            .unwrap();
        s.units.push(Unit {
            id: s.next_id,
            team: 1,
            owner: 1,
            card: 2,
            kind,
            pos,
            heading: std::f32::consts::PI,
            hp: tank.hp,
            morale: 100.,
            born: s.tick,
            ammo: tank.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; tank.weapons.len()],
            weapons: vec![default(); tank.weapons.len()],
            ..default()
        });
        s.next_id += 1;
    }
}

// Preview the longest selectable route on each side with all its flags secured.
pub(super) fn lines(app: &mut App, folder: PathBuf) {
    let map = std::env::var("ISLE_BOARD")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let mut g = app.world_mut().resource_mut::<Game>();
    g.board = map;
    g.launch(Room::Practice);
    g.settings = Settings {
        edge: 0,
        fog: false,
        ..default()
    };
    g.sim = None;
    g.guidance_dismissed = true;
    g.opening_view = false;
    app.insert_resource(Frame(0)).add_systems(
        Update,
        (move |mut g: ResMut<Game>,
               mut frame: ResMut<Frame>,
               mut commands: Commands,
               mut exit: MessageWriter<AppExit>| {
            let f = frame.0;
            let team = usize::from(f >= 155);
            let stops = &isle_rules::freight_line(map, team).unwrap().stops;
            let last = stops.len() - 1;
            if f == 0 || f == 155 {
                g.clear_task();
                g.feedback = default();
                g.notice_time = 0.;
                let mut s = State::default();
                assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
                s.host_on_ember = team == 1;
                assert!(s.apply(0, Order::Ready) && s.apply(1, Order::Ready));
                for stop in stops {
                    s.zones[stop.flag].owner = Some(team);
                }
                g.view.state = s.for_seat(0);
            }
            if f == 85 || f == 166 {
                g.perform(Action::Station(last));
                g.perform(Action::Card(0));
                g.perform(Action::Roster);
            }
            let side = if team == 0 { -1. } else { 1. };
            g.zoom = g.zoom_for_width(if map == 3 || map == 0 { 21000. } else { 16000. });
            g.focus_point([side * 4050., if map == 1 { -3900. } else { 0. }]);
            g.cursor = Some(g.project(g.map().zones[stops[last].flag].pos));
            if f == 135 || f == 200 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("line-{map}-{team}.png"))));
            }
            if f == 225 {
                exit.write(AppExit::Success);
            }
            frame.0 += 1;
        })
        .after(refresh)
        .before(hud::paint),
    );
}
