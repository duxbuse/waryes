//! A visible street target, then an impact at a second location. No
//! attacker is included in either of the incoming damage reports.
use super::*;
use bevy::time::TimeUpdateStrategy;
use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
use std::time::Duration;

const SHOTS: [&str; 14] = [
    "blocked",
    "step",
    "suppressed",
    "routing",
    "stop",
    "focus",
    "priority",
    "boarding",
    "sending",
    "rejected",
    "partial",
    "replay-status",
    "aa-acquisition",
    "travel-eta",
];

fn setup(g: &mut Game) {
    g.board = 0;
    g.launch(Room::Practice);
    g.sim = None;
    g.settings.edge = 0;
    g.settings.fog = false;
    g.guidance_dismissed = true;
    g.selected = vec![1];
    let tank = |id, name: &str, pos, owner| {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let data = &catalog().units[kind];
        Unit {
            id,
            owner,
            pos,
            team: owner,
            kind,
            heading: owner as f32 * std::f32::consts::PI,
            hp: data.hp,
            morale: 100.,
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            ..default()
        }
    };
    let [x, z] = g.atlas_position(-24., -38.4);
    let s = &mut g.view.state;
    s.phase = Phase::Playing;
    s.tick = 14 * 60 * HZ;
    s.units = vec![
        tank(1, "sdf_bastion_mbt", [x - 145., z], 0),
        tank(2, "vanguard_hunter_tank", [x + 145., z], 1),
        tank(3, "sdf_bastion_mbt", [x + 200., z + 30.], 0),
        tank(4, "sdf_bastion_mbt", [ROAD_X, 0.], 0),
        tank(5, "sdf_bastion_commander", [ROAD_X - 250., -170.], 0),
    ];
    s.units[0].orders = vec![Command::Attack(2)];
}

fn stage(g: &mut Game, n: usize) {
    let [x, z] = g.atlas_position(-24., -38.4);
    match n {
        0 => {
            g.zoom = g.zoom_for_width(780.);
            g.focus_point([x, z]);
        }
        1 => g.view.state.units[0].path.push([x - 145., z + 10.]),
        2 => {
            let unit = &mut g.view.state.units[0];
            unit.path.clear();
            unit.suppression = 80.;
            unit.morale = 18.;
        }
        3 => {
            let unit = &mut g.view.state.units[0];
            unit.routing = true;
            unit.morale = 0.;
        }
        4 | 6 => {
            g.view.state.units[0].routing = false;
            g.view.state.units[0].morale = 55.;
            g.view.state.units[0].suppression = 30.;
            g.perform(Action::Advance);
            let mut next = g.view.state.clone();
            next.tick += 8;
            let target = &mut next.units[if n == 4 { 3 } else { 4 }];
            target.hp *= 0.6;
            next.combat = vec![CombatEvent {
                id: n as u32,
                tick: next.tick,
                source: None,
                impact: Some(Impact {
                    pos: target.pos,
                    unit: Some(CombatUnit::from(&*target)),
                    outcome: Outcome::Penetration,
                }),
            }];
            g.check_advance(&next);
            g.view.state = next;
        }
        5 => {
            let focus = hud::layout(g)
                .into_iter()
                .find_map(|i| i.action.filter(|a| matches!(a, Action::Focus(_))));
            g.perform(focus.expect("advance focus"));
        }
        7 => {
            g.launch(Room::Practice);
            g.perform(Action::Vote);
            let (squad, carrier) = g
                .state()
                .units
                .iter()
                .find_map(|u| u.mounted.map(|id| (u.id, id)))
                .unwrap();
            let s = g.sim.as_mut().unwrap();
            s.credits[0] = 1500;
            let pickup = [ROAD_X - 80., 0.];
            s.units.iter_mut().find(|u| u.id == carrier).unwrap().pos = [ROAD_X - 950., 0.];
            g.sync();
            g.perform(Action::Select(carrier));
            g.perform(Action::Command(Command::Unload));
            g.sim
                .as_mut()
                .unwrap()
                .units
                .iter_mut()
                .find(|u| u.id == carrier)
                .unwrap()
                .pos = pickup;
            g.sync();
            g.perform(Action::Select(squad));
            g.target([ROAD_X - 700., 340.], false, None);
            g.target(pickup, true, Some(carrier));
            assert_eq!(
                g.unit(squad).unwrap().orders.last(),
                Some(&Command::Mount(carrier))
            );
            g.zoom = g.zoom_for_width(1700.);
            g.focus_point([ROAD_X - 515., 170.]);
        }
        8 => {
            g.perform(Action::Clear);
            let card = g.state().remaining[0].iter().position(|&n| n >= 2).unwrap();
            g.perform(Action::Plan);
            for i in 0..2 {
                g.perform(Action::Card(card));
                g.perform(Action::Gate(Some(i)));
                g.perform(Action::Mode(Mode::Fast));
                g.target(g.map().zones[i].pos, false, None);
            }
            // Stage the wait, then use the local simulation to reject this draft.
            g.wave.editing = false;
            g.wave.confirmed = true;
            g.wave.submitted = Some(1);
            g.zoom = 1.;
            g.focus_point([0., 0.]);
        }
        9 => {
            let card = g.wave.items[0].card;
            g.sim.as_mut().unwrap().remaining[0][card] = 1;
            g.wave.submitted = None;
            g.flush_wave();
            assert!(g.wave.editing && g.wave.items.len() == 2);
        }
        10 => {
            g.board = 3;
            g.launch(Room::Practice);
            g.perform(Action::Vote);
            g.selected.clear();
            let edge = (1..150)
                .map(|x| -100. * x as f32)
                .find(|x| g.map().walkable([*x, 7000.]))
                .unwrap();
            let shore = g.map().nearby_ground([edge - 300., 7000.]).unwrap();
            let water = [edge + 600., 7150.];
            assert!(g.map().nearby_ground(water).is_none());
            let sim = g.sim.as_mut().unwrap();
            for (class, pos) in [("TNK", shore), ("HEL", [edge + 100., 6840.])] {
                let unit = sim
                    .units
                    .iter_mut()
                    .find(|u| {
                        u.owner == 0 && u.present() && catalog().units[u.kind].category == class
                    })
                    .unwrap();
                unit.pos = pos;
                g.selected.push(unit.id);
            }
            g.sync();
            g.zoom = g.zoom_for_width(2400.);
            g.focus_point([edge + 150., 7000.]);
            g.target(water, false, None);
            assert!(g.notice.contains("1 of 2 units"), "{}", g.notice);
        }
        11 => {
            setup(g);
            g.selected.clear();
            let s = &mut g.view.state;
            s.units.drain(..2);
            s.units[0].pos = [ROAD_X - 300., 0.];
            s.units[0].kind = catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_centurion_apc")
                .unwrap();
            s.units[1].suppression = 90.;
            s.units[2].kind = catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_command_squad")
                .unwrap();
            s.units[2].mounted = Some(s.units[0].id);
            g.history(0.);
            g.view.state.tick += HZ;
            g.history(0.);
            g.view.connected = false;
            g.perform(Action::Replay);
            g.paused = true;
            g.zoom = g.zoom_for_width(1200.);
            g.focus_point([ROAD_X - 150., 0.]);
            assert!(g.command_carriers().contains(&3));
            assert!(g.unit(4).unwrap().suppression >= 80.);
        }
        12 => {
            setup(g);
            let kind = |id| catalog().units.iter().position(|d| d.id == id).unwrap();
            let s = &mut g.view.state;
            s.units.truncate(2);
            let aa = &mut s.units[0];
            aa.pos = [ROAD_X - 350., 0.];
            aa.kind = kind("sdf_manpads");
            aa.hp = 4.;
            aa.ammo = vec![3];
            aa.timers = vec![0.];
            aa.aim = HZ;
            aa.target = Some(2);
            let plane = &mut s.units[1];
            plane.kind = kind("vanguard_talon_interceptor");
            plane.hp = catalog().units[plane.kind].hp;
            plane.pos = [ROAD_X + 50., 0.];
            plane.ammo.clear();
            g.zoom = g.zoom_for_width(1400.);
            g.focus_point([ROAD_X - 150., 0.]);
        }
        13 => {
            let s = &mut g.view.state;
            let dest = s.map().zones[5].pos;
            let map = s.map();
            let start = map.entries[0][1];
            let card = s.decks[0]
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == "sdf_bastion_mbt")
                .unwrap();
            s.deliveries.push(isle_rules::Delivery {
                card,
                gate: 1,
                movement: Travel::Fast,
                tick: s.tick + 3 * HZ,
                pos: dest,
                ..default()
            });
            s.units.truncate(1);
            let u = &mut s.units[0];
            u.kind = s.decks[0].cards[card].unit;
            u.pos = start;
            u.hp = catalog().units[u.kind].hp;
            u.ammo = catalog().units[u.kind]
                .weapons
                .iter()
                .map(|w| w.ammo)
                .collect();
            u.timers = vec![0.; u.ammo.len()];
            u.target = None;
            u.aim = 0;
            u.heading = 0.;
            u.orders = vec![Command::Fast(dest)];
            u.path = map.route(start, dest, true);
            g.zoom = g.zoom_for_width(5300.);
            g.focus_point(start);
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
            let n = (*frame - 1) / 40;
            if n == SHOTS.len() {
                exit.write(AppExit::Success);
            } else if *frame % 40 == 1 {
                stage(&mut g, n);
            } else if *frame % 40 == 22 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("{}.png", SHOTS[n]))));
            }
        })
        .after(refresh)
        .before(controls::input),
    );
}

#[test]
fn staged_street_fire_keeps_the_attacker_selected() {
    let mut g = Game::default();
    setup(&mut g);
    assert!(g.state().attack_blocked(&g.state().units[0], 2));
    for n in 0..7 {
        stage(&mut g, n);
        g.feedback.update(&g.view.state, 0, 0.1);
        assert_eq!(g.selected, [1]);
        if n == 5 {
            assert!(
                g.project(g.view.state.units[3].pos)
                    .distance(g.field_rect().center())
                    < 2.
            );
        }
        if n == 6 {
            assert!(
                hud::layout(&g)
                    .iter()
                    .any(|i| i.action == Some(Action::Focus(g.view.state.units[4].pos)))
            );
        }
    }
}

#[test]
fn staged_pickup_and_wave_go_through_order_dispatch() {
    let mut g = Game::default();
    setup(&mut g);
    for n in 7..SHOTS.len() {
        stage(&mut g, n);
    }
}
