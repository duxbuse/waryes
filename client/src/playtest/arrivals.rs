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
    timing: Timing,
}

const ARRIVAL_FPS: i32 = 24;
const DEPARTURE_FPS: i32 = 12;
const WARMUP: i32 = -12;
const LAST_REMOVAL: i32 = 6;

struct Timing {
    remove_at: Option<i32>,
    frames: i32,
}

impl Timing {
    // Rehearse the same fixed steps without rendering so the stills cover
    // the whole manoeuvre. The warmup frame restores the starting draft.
    fn measure(game: &mut Game, leaving: bool, dt: f32) -> Self {
        let (add, last_add, fps): (fn(&mut Game, i32), _, _) = if leaving {
            (departures, 4, DEPARTURE_FPS)
        } else {
            (arrivals, 32, ARRIVAL_FPS)
        };
        add(game, WARMUP);
        let mut frames = 0;
        while frames <= last_add
            || game
                .armoury
                .muster
                .formations()
                .iter()
                .any(|b| b.arrival.is_some())
        {
            add(game, frames);
            game.armoury.muster.advance(dt);
            frames += 1;
        }
        frames += fps / 2;
        let remove_at = leaving.then_some(frames);
        if let Some(start) = remove_at {
            while frames <= start + LAST_REMOVAL || !game.armoury.muster.departures().is_empty() {
                remove(game, frames - start);
                game.armoury.muster.advance(dt);
                frames += 1;
            }
            frames += fps / 2;
        }
        Self { remove_at, frames }
    }

    fn finished(&self, index: i32) -> bool {
        // Only the arrival take includes the two static capacity views.
        index >= self.frames + if self.remove_at.is_none() { 2 } else { 0 }
    }

    fn capture(&self, game: &mut Game, index: i32, movie: bool) -> Option<String> {
        let sample = |first, last, count| {
            (0..count).any(|i| first + i * (last - first) / (count - 1) == index)
        };
        if let Some(start) = self.remove_at {
            departures(game, index);
            remove(game, index - start);
            (index >= 0
                && (movie || sample(0, start - 1, 5) || sample(start + 1, self.frames - 1, 5)))
            .then(|| format!("departure-{index:03}.png"))
        } else if index >= self.frames {
            let airborne = catalog()
                .divisions
                .iter()
                .position(|d| d.id == "sdf_101st_airborne")
                .unwrap();
            let helicopters_first = index == self.frames;
            game.armoury
                .stage(capacity::maximum(airborne, helicopters_first));
            Some(
                if helicopters_first {
                    "air-assault.png"
                } else {
                    "maximum.png"
                }
                .into(),
            )
        } else {
            arrivals(game, index);
            (index >= 0 && (movie || sample(0, self.frames - 1, 7)))
                .then(|| format!("arrival-{index:03}.png"))
        }
    }
}

pub(super) fn install(app: &mut App, folder: PathBuf, departures: bool) {
    let mut game = app.world_mut().resource_mut::<Game>();
    game.perform(Action::Editor);
    game.settings.reduced_flashes = false;
    let fps = if departures {
        DEPARTURE_FPS
    } else {
        ARRIVAL_FPS
    };
    let step = Duration::from_secs_f64(1. / f64::from(fps));
    let timing = Timing::measure(&mut game, departures, step.as_secs_f32());
    app.insert_resource(Take {
        folder,
        frame: WARMUP,
        pending: 0,
        movie: std::env::var_os("ISLE_MOVIE").is_some(),
        timing,
    })
    .insert_resource(TimeUpdateStrategy::ManualDuration(step))
    .add_systems(Update, frame.after(refresh).before(controls::input));
}

fn arrivals(g: &mut Game, index: i32) {
    let data = catalog();
    match index {
        WARMUP => {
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
        WARMUP => {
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
        _ => {}
    }
}

fn remove(g: &mut Game, offset: i32) {
    if matches!(offset, 0 | 4 | LAST_REMOVAL) {
        // Remove the first arrival, then the lift and finally the tank.
        let count = g.armoury.muster.formations().len();
        let selected = if offset == 0 { count - 3 } else { count - 1 };
        g.armoury.change(Edit::Formation(selected)).unwrap();
        g.armoury.change(Edit::Remove).unwrap();
    }
}

fn frame(
    mut game: ResMut<Game>,
    mut take: ResMut<Take>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let index = take.frame;
    if take.timing.finished(index) {
        if take.pending == 0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    take.frame += 1;
    game.cursor = None;
    let Some(name) = take.timing.capture(&mut game, index, take.movie) else {
        return;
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
fn a_longer_approach_keeps_all_three_cards_until_the_last_arrival_has_parked() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    // Simulate a longer approach without changing the unit catalogue.
    let dt = 0.5 / DEPARTURE_FPS as f32;
    let timing = Timing::measure(&mut game, true, dt);
    assert_eq!(timing.capture(&mut game, WARMUP, true), None);
    let parked_count = game.armoury.muster.formations().len() + 3;
    let mut parked_at = None;
    for index in 0..timing.frames {
        assert!(timing.capture(&mut game, index, true).is_some());
        let yard = &mut game.armoury.muster;
        if index >= 4 {
            if yard.formations().len() < parked_count {
                let parked = parked_at.expect("removed a card before all three arrived");
                assert_eq!(index - parked, DEPARTURE_FPS / 2);
                return;
            }
            if yard.formations().iter().all(|bay| bay.arrival.is_none()) {
                parked_at.get_or_insert(index);
            }
        }
        yard.advance(dt);
    }
    panic!("no vehicles left the yard");
}

#[test]
fn the_departure_take_boards_both_squads_and_leaves_the_original_draft() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    let dt = 1. / DEPARTURE_FPS as f32;
    let timing = Timing::measure(&mut game, true, dt);
    let remove_at = timing.remove_at.unwrap();
    assert_eq!(timing.capture(&mut game, WARMUP, false), None);
    let original = game.armoury.muster.formations().to_vec();
    let mut stills = Vec::new();
    let mut empty_frames = 0;
    for index in 0..timing.frames {
        if timing.capture(&mut game, index, false).is_some() {
            stills.push(index);
        }
        let yard = &mut game.armoury.muster;
        if index == remove_at - 1 {
            let added = &yard.formations()[original.len()..];
            assert_eq!(added.len(), 3);
            assert!(added[0].card.transport.is_some() && !added[0].helicopter());
            assert!(added[1].card.transport.is_none());
            assert!(added[2].helicopter() && added[2].card.transport.is_some());
            assert!(added.iter().all(|bay| bay.arrival.is_none()));
        }
        if index == remove_at + LAST_REMOVAL {
            assert_eq!(yard.formations(), original);
            assert_eq!(yard.departures().len(), 3);
        }
        if index > remove_at + LAST_REMOVAL && yard.departures().is_empty() {
            empty_frames += 1;
        }
        yard.advance(dt);
    }
    assert!(game.armoury.muster.departures().is_empty());
    assert_eq!(empty_frames, DEPARTURE_FPS / 2);
    assert!(timing.finished(timing.frames));
    assert_eq!(stills.len(), 10);
    assert_eq!(
        (stills[0], stills[4], stills[9]),
        (0, remove_at - 1, timing.frames - 1)
    );
}

#[test]
fn the_arrival_take_reaches_both_capacity_limits() {
    let mut game = Game::default();
    game.perform(Action::Editor);
    let dt = 1. / ARRIVAL_FPS as f32;
    let timing = Timing::measure(&mut game, false, dt);
    let mut stills = Vec::new();
    for index in WARMUP..timing.frames + 2 {
        assert!(!timing.finished(index));
        if let Some(name) = timing.capture(&mut game, index, false) {
            stills.push(name);
        }
        let groups = game.armoury.muster.formations();
        if index == 32 {
            assert_eq!(groups.iter().filter(|b| b.arrival.is_some()).count(), 3);
        }
        if index == timing.frames - 1 {
            assert!(groups.iter().all(|b| b.arrival.is_none()));
        }
        if index >= timing.frames {
            let helicopters = groups.iter().filter(|b| b.helicopter()).count();
            assert_eq!(
                (groups.len(), helicopters),
                if index == timing.frames {
                    (37, 22)
                } else {
                    (38, 20)
                }
            );
            assert!(groups.iter().all(|b| b.arrival.is_none()));
        }
        game.armoury.muster.advance(dt);
    }
    assert!(timing.finished(timing.frames + 2));
    assert_eq!(stills.len(), 9);
    assert_eq!(stills[6], format!("arrival-{:03}.png", timing.frames - 1));
    assert_eq!(stills[7..], ["air-assault.png", "maximum.png"]);
}
