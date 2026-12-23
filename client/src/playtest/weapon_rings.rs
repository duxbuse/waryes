//! Run the real simulation against stationary practice targets at 30 fps.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

const CUTS: [i32; 7] = [0, 195, 270, 345, 450, 570, 630];
const END: i32 = 705;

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
                if let Some(scene) = CUTS.iter().position(|&cut| cut == f) {
                    battle = engagement(&mut g, scene);
                    g.feedback = default();
                }
                if (0..END).contains(&f) {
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
                if f == END + 45 {
                    exit.write(AppExit::Success);
                }
                let shots = [10, 31, 86, 181, 237, 297, 385, 441, 484, 527, 612, 641, 675];
                if (0..END).contains(&f) && (movie || shots.contains(&f)) {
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
    g.zoom = g.zoom_for_width([91., 91., 610., 91., 480., 120., 120.][scene]);
    g.focus_point(if wide { [-3330., 805.] } else { [-3486., 806.] });
    let point = |x, y, height| {
        g.ground(g.size * vec2(x, y) + Vec2::Y * height * 0.6 / g.metres_per_pixel())
    };
    let origin = point(
        if sky { 0.15 } else { 0.26 },
        0.54,
        if sky { 64. } else { 1.6 },
    );
    let target = point(if scene >= 3 { 0.59 } else { 0.748 }, 0.365, 1.6);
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
        5 | 6 => "sdf_tremor_cannon",
        _ => "sdf_bastion_mbt",
    };
    let mut gunner = make(1, 0, source, origin);
    if scene == 5 {
        let aim = Vec2::from(origin) + Vec2::from_angle(bearing) * 3000.;
        gunner.orders = vec![Command::AttackGround(aim.into())];
        s.units = vec![gunner];
    } else {
        let enemy = if scene == 6 {
            // Infantry inside the cannon's minimum range arrive mid-reload.
            gunner.timers[0] = 15.;
            gunner.ammo[0] -= 3;
            "sdf_trooper"
        } else {
            "vanguard_hunter_tank"
        };
        let defender = make(2, 1, enemy, target);
        gunner.orders = vec![Command::Attack(defender.id)];
        s.units = vec![gunner, defender];
    }
    if scene < 5 && scene != 1 {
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

#[test]
fn tremor_rifle_can_track_infantry_while_the_cannon_reloads() {
    use isle_rules::WeaponPhase;
    let mut g = Game::default();
    g.launch(Room::Practice);
    for (scene, armoured) in [(5, false), (6, false), (6, true)] {
        let mut battle = engagement(&mut g, scene);
        if armoured {
            battle.units[1].kind = catalog()
                .units
                .iter()
                .position(|u| u.id == "vanguard_infantry")
                .unwrap();
        }
        for _ in 0..HZ / 4 {
            battle.step();
        }
        let view = battle.for_seat(0);
        let gun = &view.units[0];
        if scene == 5 {
            assert!(matches!(gun.weapon_phase(0), WeaponPhase::Aiming(_)));
            assert_eq!(gun.weapon_phase(1), WeaponPhase::Idle);
        } else if armoured {
            assert!(matches!(
                gun.weapon_phase(1),
                WeaponPhase::Held | WeaponPhase::Idle
            ));
        } else {
            assert!(matches!(gun.weapon_phase(0), WeaponPhase::Reloading(_)));
            assert!(matches!(gun.weapon_phase(1), WeaponPhase::Aiming(_)));
        }
    }
}
