//! Run the real simulation against stationary practice targets at 30 fps.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

const CUTS: [i32; 6] = [0, 195, 270, 345, 450, 570];

#[derive(Resource)]
struct Frame(i32);

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings {
        edge: 0,
        fog: false,
        ..default()
    };
    g.sim = None;
    g.view.state.phase = Phase::Playing;
    let mut battle = State::default();
    let movie = std::env::var_os("ISLE_MOVIE").is_some();
    app.insert_resource(Frame(-60))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(
            Update,
            (move |mut g: ResMut<Game>, mut frame: ResMut<Frame>| {
                let f = frame.0;
                if let Some(scene) = CUTS[..5].iter().position(|&cut| cut == f) {
                    battle = engagement(&mut g, scene);
                    g.feedback = default();
                }
                if (0..CUTS[5]).contains(&f) {
                    for _ in 0..HZ / 30 {
                        battle.step();
                    }
                    g.view.state = battle.for_seat(0);
                }
                frame.0 += 1;
            })
            .before(refresh),
        )
        .add_systems(
            Update,
            (move |frame: Res<Frame>, mut commands: Commands, mut exit: MessageWriter<AppExit>| {
                let f = frame.0 - 1;
                if f == CUTS[5] + 45 {
                    exit.write(AppExit::Success);
                }
                if (0..CUTS[5]).contains(&f)
                    && (movie
                        || matches!(f, 10 | 31 | 86 | 181 | 237 | 297 | 385 | 441 | 484 | 527))
                {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(folder.join(format!("rings-{f:03}.png"))));
                }
            })
            .after(hud::paint),
        );
}

fn engagement(g: &mut Game, scene: usize) -> State {
    let wide = scene == 4;
    let sky = scene == 2;
    g.yaw = -0.19;
    g.zoom = g.zoom_for_width([91., 91., 610., 91., 480.][scene]);
    g.focus_point(if wide { [-3330., 805.] } else { [-3486., 806.] });
    let point = |x, y, height| {
        g.ground(g.size * vec2(x, y) + Vec2::Y * height * 0.6 / g.metres_per_pixel())
    };
    let origin = point(
        if sky { 0.15 } else { 0.26 },
        0.54,
        if sky { 64. } else { 1.6 },
    );
    let target = point(0.748, 0.365, 1.6);
    let bearing = (Vec2::from(target) - Vec2::from(origin)).to_angle();
    let make = |id: u32, team: usize, name: &str, pos: Point| {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let data = &catalog().units[kind];
        let mut u = Unit {
            id: (scene * 100) as u32 + id,
            team,
            owner: team,
            kind,
            pos,
            heading: bearing + std::f32::consts::PI * team as f32,
            hp: data.hp,
            morale: 100.,
            ..default()
        };
        if team == 0 {
            u.ammo = data.weapons.iter().map(|w| w.ammo).collect();
            u.timers = vec![0.; data.weapons.len()];
        } else {
            // Keep the range targets present for the entire firing cycle.
            u.hp = 10000.;
            u.morale = 10000.;
        }
        u
    };
    let mut s = State::default();
    s.enable_combat_feedback();
    s.phase = Phase::Playing;
    s.tick = 300 * HZ + CUTS[scene] as u32 * 2;
    let source = match scene {
        2 => "sdf_skyfortress_destroyer",
        3 => "sdf_behemoth",
        _ => "sdf_bastion_mbt",
    };
    let tank = make(2, 1, "vanguard_hunter_tank", target);
    let mut gunner = make(1, 0, source, origin);
    gunner.orders = vec![Command::Attack(tank.id)];
    s.units = vec![gunner, tank];
    if scene != 1 {
        s.units.push(make(
            3,
            1,
            "vanguard_command_squad",
            point(0.644, 0.747, 0.),
        ));
    }
    if wide {
        for (i, (x, y)) in [
            (0.10, 0.48),
            (0.17, 0.42),
            (0.35, 0.43),
            (0.43, 0.50),
            (0.15, 0.68),
            (0.22, 0.73),
            (0.32, 0.66),
            (0.41, 0.73),
            (0.49, 0.64),
            (0.30, 0.32),
        ]
        .into_iter()
        .enumerate()
        {
            let mut u = make(10 + i as u32, 0, "sdf_bastion_mbt", point(x, y, 1.6));
            u.scan = s.tick + i as u32 * 8;
            s.units.push(u);
        }
        for (i, (x, y)) in [(0.63, 0.32), (0.67, 0.50), (0.81, 0.51), (0.75, 0.65)]
            .into_iter()
            .enumerate()
        {
            s.units.push(make(
                30 + i as u32,
                1,
                "vanguard_hunter_tank",
                point(x, y, 1.6),
            ));
        }
    }
    g.selected = vec![s.units[0].id];
    s
}
