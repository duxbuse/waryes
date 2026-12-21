//! A crowded Abbey, two ownership changes, and simultaneous reports from
//! two other flags. The staged player view contains no opposing orders.
use super::*;
use bevy::time::TimeUpdateStrategy;
use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
use std::time::Duration;

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.launch(Room::Practice);
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = false;
    g.sim = None;
    g.selected = vec![34];
    let s = &mut g.view.state;
    s.phase = Phase::Playing;
    s.zones[0].owner = Some(0);
    let mut unit = |id, profile: &str, pos| {
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == profile)
            .unwrap();
        s.units.push(Unit {
            id,
            kind,
            pos,
            routing: id == 35,
            mounted: (id == 33).then_some(32),
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        });
    };
    let sites = [[-1550., 170.], [-545., 150.], [545., 130.], [1500., 90.]];
    for i in 0..28 {
        let [x, y] = sites[i % 4];
        unit(
            i as u32 + 1,
            "sdf_trooper",
            [x + (i / 4) as f32 * 19. - 57., y],
        );
    }
    unit(31, "sdf_command_squad", sites[0]);
    unit(32, "sdf_centurion_apc", sites[1]);
    unit(33, "sdf_command_squad", sites[1]);
    unit(34, "sdf_trooper", sites[2]);
    unit(35, "sdf_trooper", sites[3]);
    unit(36, "sdf_command_squad", maps::get(0).zones[2].pos);
    unit(37, "sdf_command_squad", maps::get(0).zones[4].pos);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 30.,
    )))
    .add_systems(
        Update,
        (move |mut g: ResMut<Game>,
               mut count: Local<u32>,
               mut commands: Commands,
               mut exit: MessageWriter<AppExit>| {
            *count += 1;
            let frame = *count;
            if frame == 2 {
                g.zoom = g.zoom_for_width(12_000.);
                g.focus_point([0., 0.]);
            }
            let s = &mut g.view.state;
            s.tick = 600 * HZ + frame * 2;
            if frame == 85 {
                s.zones[5].owner = Some(0);
            }
            if frame == 110 {
                s.zones[0].owner = Some(1);
            }
            if frame == 135 {
                for (id, unit, outcome) in
                    [(1, 36, Outcome::Destroyed), (2, 37, Outcome::Penetration)]
                {
                    let target = s.units.iter().find(|u| u.id == unit).unwrap();
                    s.combat.push(CombatEvent {
                        id,
                        tick: s.tick,
                        source: None,
                        impact: Some(Impact {
                            pos: target.pos,
                            unit: Some(CombatUnit::from(target)),
                            outcome,
                        }),
                    });
                }
                s.units.retain(|u| u.id != 36);
            }
            if frame == 160 {
                g.perform(Action::ResetView);
            }
            let name = match frame {
                80 => "crowded",
                105 => "capture",
                130 => "loss",
                155 => "warning",
                180 => "overview",
                210 => {
                    exit.write(AppExit::Success);
                    return;
                }
                _ => return,
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(folder.join(format!("{name}.png"))));
        })
        .before(refresh),
    );
}
