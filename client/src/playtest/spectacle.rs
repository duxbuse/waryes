//! A filtered, scripted exchange. Inspect three lanes at 1.5 km, then
//! follow the centre lane down to a wreck at the normal 480 m Inspect zoom.
use super::*;
use bevy::time::TimeUpdateStrategy;
use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
use std::time::Duration;

const LENGTH: i32 = 180;

#[derive(Resource)]
struct Take(i32);

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.settings.reduced_flashes = false;
    g.sim = None;
    place_units(&mut g.view.state);

    let mut movie = std::env::var_os("ISLE_MOVIE").map(|_| {
        g.playlist.skip(4);
        let file = fs::File::create(folder.join("spectacle.s16")).unwrap();
        (
            std::io::BufWriter::new(file),
            audio::OfflineMixer::with_score(),
        )
    });
    app.insert_resource(Take(-60))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 30.,
        )))
        .add_systems(Update, stage.before(refresh))
        .add_systems(
            Update,
            (|mut g: ResMut<Game>| animation::resolve_contacts(&mut g, 0.65))
                .after(present_combat)
                .before(fog::draw),
        )
        .add_systems(
            Update,
            (move |g: Res<Game>,
                   take: Res<Take>,
                   mut commands: Commands,
                   mut exit: MessageWriter<AppExit>| {
                let i = take.0 - 1;
                if i == LENGTH + 45 {
                    exit.write(AppExit::Success);
                }
                if !(0..LENGTH).contains(&i) {
                    return;
                }
                let name = if let Some((file, mixer)) = &mut movie {
                    for sample in mixer.frame(&g).as_flattened() {
                        file.write_all(&sample.to_le_bytes()).unwrap();
                    }
                    if i == LENGTH - 1 {
                        file.flush().unwrap();
                    }
                    format!("motion-{i:03}")
                } else {
                    match i {
                        41 => "volley",
                        45 => "hits",
                        72 => "loss",
                        111 => "muzzle",
                        115 => "blast",
                        121 => "debris",
                        175 => "wreck",
                        _ => return,
                    }
                    .into()
                };
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(folder.join(format!("{name}.png"))));
            })
            .after(present_combat),
        );
}

fn place_units(state: &mut State) {
    state.phase = Phase::Playing;
    let mut place = |id, profile: &str, x: f32, z: f32| {
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == profile)
            .unwrap();
        let team = usize::from(id > 3);
        state.units.push(Unit {
            id,
            kind,
            team,
            owner: team,
            pos: [ROAD_X + x, z],
            heading: team as f32 * std::f32::consts::PI,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        });
    };
    place(1, "sdf_centurion_mk3", -331., -204.);
    place(2, "sdf_bastion_mbt", -134., 12.);
    place(3, "sdf_field_gun_heavy_lascannon", -345., 192.);
    place(4, "vanguard_hunter_tank", 290., -203.);
    place(5, "vanguard_hunter_tank_laser", 136., -5.);
    place(6, "vanguard_missile_tank", 325., 216.);
}

fn stage(mut g: ResMut<Game>, mut take: ResMut<Take>) {
    let frame = take.0;
    take.0 += 1;
    stage_frame(&mut g, frame);
}

fn stage_frame(g: &mut Game, frame: i32) {
    let t = ((frame - 75) as f32 / 28.).clamp(0., 1.);
    let ease = t * t * (3. - 2. * t);
    g.zoom = g.zoom_for_width(1500. - 1020. * ease);
    g.focus_point([ROAD_X, 0.]);

    let state = &mut g.view.state;
    state.tick = 300 * HZ + frame.max(0) as u32 * 2;
    state.combat.clear();
    use Outcome::*;
    for (n, (when, gun, slot, target, outcome)) in [
        (12, 5, 0, 2, Glance),
        (21, 6, 0, 3, Miss),
        (40, 1, 2, 4, Penetration),
        (40, 2, 0, 5, Penetration),
        (40, 3, 0, 6, Glance),
        (58, 4, 1, 1, Miss),
        (68, 3, 0, 6, Destroyed),
        (86, 5, 0, 2, Penetration),
        (110, 2, 0, 5, Destroyed),
    ]
    .into_iter()
    .enumerate()
    {
        if frame != when {
            continue;
        }
        let gun = state.units.iter().find(|u| u.id == gun).unwrap();
        let victim = state.units.iter().find(|u| u.id == target).unwrap();
        state.combat.push(CombatEvent {
            id: n as u32 + 1,
            tick: state.tick,
            source: Some(Launch::new(CombatUnit::from(gun), slot)),
            impact: Some(Impact {
                pos: victim.pos,
                unit: Some(CombatUnit::from(victim)),
                outcome,
            }),
        });
    }
}

#[test]
fn staged_spectacle_resolves_the_beam_immediately_and_the_cannon_at_contact() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    place_units(&mut g.view.state);
    for frame in 0..=121 {
        stage_frame(&mut g, frame);
        g.feedback.update(&g.view.state, 0, 1. / 30.);
        animation::resolve_contacts(&mut g, 0.65);
        let units = &g.view.state.units;
        assert_eq!(units.iter().any(|u| u.id == 6), frame < 68, "frame {frame}");
        assert_eq!(
            units.iter().any(|u| u.id == 5),
            frame < 115,
            "frame {frame}"
        );
        if let Some(u) = units.iter().find(|u| u.id == 5) {
            let hp = catalog().units[u.kind].hp;
            assert_eq!(
                u.hp,
                if frame < 45 { hp } else { hp * 0.65 },
                "frame {frame}"
            );
        }
    }
}
