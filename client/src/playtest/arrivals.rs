//! Fixed-rate in-game captures of live edits, boarding and deck capacity.
use super::*;
use crate::hud::armoury::muster::capacity;
use bevy::{render::view::screenshot::ScreenshotCaptured, time::TimeUpdateStrategy};
use std::time::Duration;

#[derive(Resource)]
struct Take {
    folder: PathBuf,
    frame: i32,
    pending: usize,
    movie: bool,
    departures: bool,
}

const DEPARTURE_FRAMES: i32 = 144;
const DEPARTURE_FPS: f64 = 12.;

pub(super) fn install(app: &mut App, folder: PathBuf, departures: bool) {
    let mut game = app.world_mut().resource_mut::<Game>();
    game.perform(Action::Editor);
    game.settings.reduced_flashes = false;
    app.insert_resource(Take {
        folder,
        frame: -12,
        pending: 0,
        movie: std::env::var_os("ISLE_MOVIE").is_some(),
        departures,
    })
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / if departures { DEPARTURE_FPS } else { 24. },
    )))
    .add_systems(Update, frame.after(refresh).before(controls::input));
}

fn stage(g: &mut Game, index: i32) {
    let data = catalog();
    let airborne = || {
        data.divisions
            .iter()
            .position(|d| d.id == "sdf_101st_airborne")
            .unwrap()
    };
    match index {
        -12 => {
            let mut deck = data.starters[0].clone();
            deck.name = "Forward detachment".into();
            deck.cards.retain(|card| {
                matches!(
                    data.units[card.unit].category.as_str(),
                    "REC" | "AA" | "ART"
                )
            });
            g.armoury.stage(deck);
        }
        0 | 15 | 32 => {
            let id = match index {
                0 => "sdf_trooper_mech",
                15 => "sdf_bastion_mbt",
                _ => "sdf_falcon_gunship_rotary",
            };
            let card = data.starters[0]
                .cards
                .iter()
                .find(|c| data.units[c.unit].id == id)
                .unwrap();
            g.armoury.stage_add(*card);
        }
        132 | 133 => g.armoury.stage(capacity::maximum(airborne(), index == 132)),
        _ => {}
    }
}

fn departures(g: &mut Game, index: i32) {
    let data = catalog();
    let starter = || {
        data.starters
            .iter()
            .find(|deck| deck.id == "starter_sdf_101st_airborne")
            .unwrap()
    };
    match index {
        -12 => {
            let mut deck = starter().clone();
            deck.name = "Rapid response".into();
            // Leave the central bays open on three different access roads.
            deck.cards.retain(|c| {
                matches!(
                    data.units[c.unit].category.as_str(),
                    "REC" | "AA" | "ART" | "LOG"
                ) && c.transport.is_none()
                    && !data.units[c.unit].helicopter
            });
            g.armoury.stage(deck);
        }
        0 | 1 | 4 => {
            let (unit, transport) = match index {
                0 => ("sdf_trooper_airborne", Some("sdf_scout_carrier")),
                1 => ("sdf_bastion_mbt", None),
                _ => ("sdf_stormtrooper_airborne", Some("sdf_grav_lander")),
            };
            let card = starter()
                .cards
                .iter()
                .find(|c| {
                    data.units[c.unit].id == unit
                        && c.transport.map(|i| data.units[i].id.as_str()) == transport
                })
                .unwrap();
            g.armoury.stage_add(*card);
        }
        70 | 74 | 76 => {
            // Remove the first arrival, then the lift and finally the tank.
            let count = g.armoury.muster.formations().len();
            let selected = if index == 70 { count - 3 } else { count - 1 };
            g.armoury.change(Edit::Formation(selected)).unwrap();
            g.armoury.change(Edit::Remove).unwrap();
        }
        _ => {}
    }
}

fn frame(
    mut game: ResMut<Game>,
    mut take: ResMut<Take>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let index = take.frame;
    let frames = if take.departures {
        DEPARTURE_FRAMES
    } else {
        134
    };
    if index >= frames {
        if take.pending == 0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    take.frame += 1;
    game.cursor = None;
    let name = if take.departures {
        departures(&mut game, index);
        if index < 0
            || (!take.movie && !matches!(index, 0 | 16 | 44 | 52 | 68 | 86 | 94 | 111 | 123 | 143))
        {
            return;
        }
        format!("departure-{index:03}.png")
    } else {
        stage(&mut game, index);
        match index {
            132 => "air-assault.png".to_string(),
            133 => "maximum.png".to_string(),
            0..=131 if take.movie || matches!(index, 0 | 16 | 38 | 53 | 74 | 107 | 131) => {
                format!("arrival-{index:03}.png")
            }
            _ => return,
        }
    };
    let path = take.folder.join(name);
    take.pending += 1;
    commands.spawn(Screenshot::primary_window()).observe(
        move |shot: On<ScreenshotCaptured>, mut take: ResMut<Take>| {
            save_to_disk(&path)(shot);
            assert!(fs::metadata(&path).is_ok_and(|file| file.len() > 0));
            take.pending -= 1;
        },
    );
}

#[test]
fn the_departure_take_boards_both_squads_and_leaves_the_original_draft() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    departures(&mut game, -12);
    let original = game.armoury.muster.formations().to_vec();
    for index in 0..DEPARTURE_FRAMES {
        departures(&mut game, index);
        let yard = &mut game.armoury.muster;
        if index == 69 {
            let added = &yard.formations()[original.len()..];
            assert_eq!(added.len(), 3);
            assert!(added[0].card.transport.is_some() && !added[0].helicopter());
            assert!(added[1].card.transport.is_none());
            assert!(added[2].helicopter() && added[2].card.transport.is_some());
            assert!(added.iter().all(|bay| bay.arrival.is_none()));
        }
        if index == 76 {
            assert_eq!(yard.formations(), original);
            assert_eq!(yard.departures().len(), 3);
        }
        yard.advance(1. / DEPARTURE_FPS as f32);
    }
    assert!(game.armoury.muster.departures().is_empty());
}

#[test]
fn the_arrival_take_reaches_both_capacity_limits() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    for index in -12..=133 {
        stage(&mut game, index);
        let groups = game.armoury.muster.formations();
        if index == 32 {
            assert_eq!(groups.iter().filter(|b| b.arrival.is_some()).count(), 3);
        }
        if index >= 132 {
            let helicopters = groups.iter().filter(|b| b.helicopter()).count();
            assert_eq!(
                (groups.len(), helicopters),
                if index == 132 { (37, 22) } else { (38, 20) }
            );
            assert!(groups.iter().all(|b| b.arrival.is_none()));
        }
        game.armoury.muster.advance(1. / 24.);
    }
}
