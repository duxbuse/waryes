//! Desktop smoke test. Compiled out of normal Linux binaries.
mod animation;
mod awareness;
mod clarity;
mod eligibility;
mod guidance;
mod interaction;
mod manoeuvre;
mod pacing;
mod passing;
mod replay_motion;
mod spectacle;
mod visibility;
use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::{fs, io::Write, path::PathBuf, time::Instant};

// Keep staged scenes on Black Isle’s straight highway. Offsets are metres.
const ROAD_X: f32 = -0.11 * maps::PLAYABLE_SIZE as f32;

#[derive(Resource)]
struct Script {
    scene: String,
    folder: PathBuf,
    start: Instant,
    capture: Option<Instant>,
    stage: usize,
    saved: Instant,
    settled_frames: usize,
}

pub fn install(app: &mut App) {
    let Ok(scene) = std::env::var("ISLE_SCENE") else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("ISLE_SHOTS").expect("ISLE_SHOTS"));
    if scene == "passing" {
        passing::install(app, folder);
        return;
    }
    if scene == "visibility" {
        visibility::install(app, folder);
        return;
    }
    if scene == "replay-motion" {
        replay_motion::install(app, folder);
        return;
    }
    if scene == "clarity" {
        clarity::install(app, folder);
        return;
    }
    if scene == "spectacle" {
        spectacle::install(app, folder);
        return;
    }
    if scene == "guidance" {
        guidance::install(app, folder);
        return;
    }
    if scene == "awareness" {
        awareness::install(app, folder);
        return;
    }
    if scene == "eligibility" {
        eligibility::install(app, folder);
        return;
    }
    if scene == "manoeuvre" {
        manoeuvre::install(app, folder);
        return;
    }
    if scene == "interaction" {
        interaction::install(app, folder);
        return;
    }
    if matches!(scene.as_str(), "animation" | "aftermath") {
        animation::install(app, folder, scene == "aftermath");
        return;
    }
    if scene == "framepacing" {
        pacing::install(app, folder);
        return;
    }
    let mut g = app.world_mut().resource_mut::<Game>();
    let (width, height) = initial_resolution();
    let window = vec2(width as f32, height as f32);
    g.size = window / g.settings.interface.scale(window);
    prepare_scene(&mut g, &scene);
    app.insert_resource(Script {
        scene,
        folder,
        start: Instant::now(),
        capture: None,
        stage: 0,
        saved: Instant::now(),
        settled_frames: 0,
    })
    .add_systems(Update, drive.after(refresh).before(controls::input));
}

#[test]
fn terrain_scenes_find_their_landmarks_on_the_playable_board() {
    for scene in [
        "ruins",
        "cityruins",
        "farmruins",
        "streetroute",
        "groveroute",
        "crossing",
        "grainstop",
        "city",
    ] {
        let mut game = Game::default();
        prepare_scene(&mut game, scene);
        let target = game.ground(game.field_rect().center());
        assert!(target.iter().all(|v| v.abs() < game.map().size * 0.5));
        if scene.ends_with("ruins") {
            assert!(game.state().buildings.contains(&0.));
        }
        if scene == "crossing" {
            assert!(game.map().walkable(target));
        }
        if scene == "grainstop" {
            assert!(
                game.map()
                    .railway()
                    .stops
                    .iter()
                    .any(|s| s.contains(target.into()))
            );
        }
        if scene == "city" {
            assert_eq!(game.board, 4);
            assert!(Vec2::from(target).distance(game.atlas_position(-3., 3.).into()) < 1.);
        }
    }
}

// Surveyed parcels and station aprons use fixed metre offsets from their
// village. Read their actual centres from the generated board.
fn farm_site(g: &Game, index: usize) -> [f32; 2] {
    g.map().districts(g.map_id()).farmland(1).yards[index]
        .centre
        .into()
}

fn grain_stop(g: &Game) -> [f32; 2] {
    g.map()
        .railway()
        .stops
        .iter()
        .find(|s| s.id == 1)
        .unwrap()
        .at
        .into()
}

fn prepare_scene(g: &mut Game, scene: &str) {
    match scene {
        "tour" | "menu" | "guest" => {}
        "impacts" => {
            g.launch(Room::Practice);
            g.sim = None; // Drive a frozen, already-filtered presentation fixture.
            g.paused = true;
            g.view.state.phase = Phase::Playing;
            g.view.state.tick = HZ;
            g.settings.reduced_flashes = false;
            g.settings.fog = false;
            encounter(g, 0);
        }
        "grove-edge" | "grove-road" => {
            // Compare the same woodland in daylight with the normal field
            // camera. Freeze the board after deployment and hide the fog.
            let (board, [x, z], width) = if scene == "grove-edge" {
                (1, [-26., 5.], 18.)
            } else {
                (0, [0., -14.], 22.)
            };
            g.board = board;
            g.settings = Settings::default();
            g.settings.edge = 0;
            g.settings.fog = false;
            g.launch(Room::Practice);
            g.sim = None;
            g.view.state.phase = Phase::Playing;
            g.view.state.tick = HZ;
            g.guidance_dismissed = true;
            g.opening_view = false;
            g.zoom = g.zoom_for_width(width * g.map().size / 100.);
            g.focus_point(g.atlas_position(x, z));
        }
        "capital" | "farmstead" | "fields" | "endline" | "grainmills" | "crosscountry"
        | "regional" | "ranger" | "park" | "reservoir" | "spillway" | "tundra" | "grainstop"
        | "viaduct" | "throat" | "foothills" | "ironrail" | "circuit" | "canal" | "reserve"
        | "crownrail" | "westline" | "nature" | "sector" | "overview" | "convoy" | "district"
        | "street" | "woods" | "crossing" | "silos" | "grain" | "orchard" | "dairy" | "hub"
        | "mills" | "suburb" | "yard" | "rail" | "port" | "city" | "tower" | "town"
        | "exchange" | "works" | "links" | "market" | "station" | "civic" | "crown" => {
            g.board = match scene {
                "district" | "street" | "woods" | "silos" | "grain" | "orchard" | "dairy"
                | "hub" | "crosscountry" | "ranger" | "park" | "reservoir" | "spillway"
                | "regional" | "grainstop" | "viaduct" | "throat" | "westline" | "reserve"
                | "nature" | "capital" | "farmstead" | "fields" | "endline" | "grainmills" => 0,
                "town" | "exchange" | "links" | "market" | "station" | "civic" | "rail"
                | "tower" | "circuit" | "canal" => 1,
                "works" | "yard" | "mills" | "ironrail" => 2,
                "crown" | "city" | "suburb" | "crownrail" => 4,
                _ => 3,
            };
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.perform(Action::Clear);
            if scene == "overview" {
                g.perform(Action::ResetView);
            }
            if scene == "convoy" {
                g.perform(Action::Inspect);
            }
            // Atlas coordinates for features, metres for close-up framing.
            let at = |x, z| g.atlas_position(x, z);
            let step = g.map().size / 100.;
            if let Some((point, width)) = match scene {
                "capital" => Some((at(29., -4.), 11.5 * step)),
                "farmstead" => Some((farm_site(g, 0), 480.)),
                "grainmills" => Some((farm_site(g, 1), 520.)),
                "fields" => Some((at(-25., -20.), 8. * step)),
                "endline" => Some((at(-16.6, -49.925), 1050.)),
                "district" => Some((at(-4., -4.), 4600.)),
                "street" => Some((at(-4., -4.), 580.)),
                "town" => Some((at(-3., -3.), 2300.)),
                "links" => Some((at(-30., -23.5), 21. * step)),
                "crosscountry" => Some((at(-25.6, -19.1), 10.5 * step)),
                "regional" => Some((at(-28.2, 2.3), 15.5 * step)),
                "reservoir" => Some((at(-26., 1.), 4200.)),
                "spillway" => Some((g.map().reservoirs[0].dam(g.map().size / 100.), 1080.)),
                "ranger" => Some((at(-24., -38.), 360.)),
                "park" => Some((at(-24., -38.), 18.5 * step)),
                "reserve" => Some((at(42., 8.), 11.2 * step)),
                "nature" => Some((at(-22., 40.), 560.)),
                "tundra" => Some((at(-40., -40.), 425.)),
                "grainstop" => Some((grain_stop(g), 1030.)),
                "throat" => Some((
                    g.map()
                        .railway()
                        .stops
                        .iter()
                        .find(|s| s.id == 22)
                        .unwrap()
                        .span()[1]
                        .into(),
                    680.,
                )),
                "viaduct" => Some((at(-10., -1.7), 580.)),
                "westline" => Some((at(-9.75, -1.7), 15.5 * step)),
                "circuit" => Some((at(0., 3.), 90. * step)),
                "canal" => Some((at(-12., -21.2), 26. * step)),
                "ironrail" => Some((at(0.5, 0.), 27. * step)),
                "foothills" => Some((at(0., -29.2), 32.5 * step)),
                "crownrail" => Some((at(0., 0.), 22.4 * step)),
                "silos" => Some((at(-25.24, -20.), 520.)),
                "grain" => Some((at(-25., -20.), 3200.)),
                "orchard" => Some((at(-29., -17.), 3200.)),
                "dairy" => Some((at(25., 20.), 3200.)),
                "hub" => Some((at(3., -23.), 3200.)),
                "city" => Some((at(-3., 3.), 7.68 * step)),
                "suburb" => Some((at(-17., 6.), 3200.)),
                "tower" => Some((at(-3.29, -20.46), 960.)),
                "rail" => Some((at(-3.403, -19.258), 690.)),
                "yard" => Some((at(-7.63, -2.105), 920.)),
                "mills" => Some((at(-8.9, -2.55), 1200.)),
                "port" => Some((at(-20.57, 10.898), 1350.)),
                "exchange" => Some((at(-3., -20.), 3200.)),
                "civic" => Some((at(-3.29, -20.224), 800.)),
                "station" => Some((at(-2.463, -20.224), 740.)),
                "works" => Some((at(-8., -3.), 3900.)),
                "market" => Some((at(4., 15.), 1980.)),
                "crown" => Some((at(-5.2, 4.8), 25.6 * step)),
                "woods" => Some((at(-40., -36.), 540.)),
                "crossing" => Some((at(0., -4.), 4000.)),
                _ => None,
            } {
                g.zoom = g.zoom_for_width(width);
                g.focus_point(point);
            }
        }
        "sight" | "optics" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            if scene == "sight" {
                g.perform(Action::Clear);
            }
            g.zoom = g.zoom_for_width(6100.);
            g.focus_point(g.atlas_position(-4.83, -4.1));
        }
        "streetroute" | "groveroute" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            let centre = if scene == "streetroute" {
                Vec2::from(g.atlas_position(-4., -4.)) + Vec2::Y * 4.
            } else {
                Vec2::from(g.atlas_position(-24., -38.)) - Vec2::Y * 300.
            };
            let map = g.map();
            let start = map.nearby_ground((centre - Vec2::X * 145.).into()).unwrap();
            let end = map.nearby_ground((centre + Vec2::X * 145.).into()).unwrap();
            let id = g.selected[0];
            let unit = g
                .sim
                .as_mut()
                .unwrap()
                .units
                .iter_mut()
                .find(|u| u.id == id)
                .unwrap();
            unit.pos = start;
            g.selected = vec![id];
            assert!(g.order(Order::Command {
                ids: vec![id],
                action: Command::Move(end),
                queue: false
            }));
            let path = &g.unit(id).unwrap().path;
            println!("PLANNED {start:?} -> {path:?}");
            assert_eq!(path.last(), Some(&end));
            assert!(path.len() > 1);
            let mut prev = start;
            for &q in path {
                assert!(map.segment_open(prev, q));
                prev = q;
            }
            g.zoom = g.zoom_for_width(520.);
            g.focus_point(centre.into());
        }
        "isleridge" | "cinderhill" | "basinridge" | "icefalls" | "crownpeak" | "intact"
        | "ruins" | "skyline" | "cityruins" | "farmruins" => {
            let (id, [x, z], width) = match scene {
                "isleridge" => (0, [-33.5, -37.2], 55.),
                "cinderhill" => (1, [-36.3, -36.9], 52.),
                "basinridge" => (2, [-29.8, -17.8], 62.),
                "icefalls" => (3, [-23.4, -34.4], 72.),
                "crownpeak" => (4, [27.2, 13.52], 48.),
                "skyline" | "cityruins" => (0, [29., -4.], 1.65),
                "farmruins" => (0, [-25., -20.], 0.48),
                _ => (0, [-4., -4.], 1.1),
            };
            g.board = id;
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.perform(Action::Clear);
            let town = g.atlas_position(x, z);
            if scene.ends_with("ruins") {
                let site = g
                    .map()
                    .buildings
                    .iter()
                    .position(|b| b.pos == town)
                    .unwrap();
                g.sim.as_mut().unwrap().buildings[site] = 0.;
                g.sync();
            }
            let point = if scene == "farmruins" {
                farm_site(g, 0)
            } else {
                town
            };
            let width = width * g.map().size / 100.;
            g.zoom = g.zoom_for_width(width);
            g.focus_point(point);
        }
        "fog" | "unshaded" => {
            g.launch(Room::Practice);
            g.settings.fog = scene == "fog";
            g.paused = true; // Only the scene driver advances the clock.
            g.perform(Action::Starter);
            g.perform(Action::Vote);
            g.perform(Action::Clear);
            g.zoom = g.zoom_for_width(17500.);
            g.focus_point(g.atlas_position(-35., 0.));
        }
        "formation" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.zoom = g.zoom_for_width(1900.);
            g.focus_point(grain_stop(g));
        }
        "host" => g.launch(Room::Lan),
        "diagnostics" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
        }
        "settings" => g.perform(Action::Settings),
        "lobby" => {
            g.perform(Action::ToggleCpu(0, 0));
            g.perform(Action::ToggleFriend(0, 1));
            g.perform(Action::ToggleFriend(1, 1));
            g.launch(Room::Lan);
        }
        "mapkey" => g.perform(Action::Guide(Some(8))),
        "guide" => g.perform(Action::Guide(Some(2))),
        "editor" => g.perform(Action::Editor),
        "teams" | "teamplay" => {
            g.perform(Action::Setup);
            for team in 0..2 {
                for n in 0..4 {
                    g.perform(Action::ToggleCpu(team, n));
                }
            }
            if scene == "teams" {
                g.perform(Action::ToggleFriend(0, 1));
                g.perform(Action::ToggleFriend(1, 1));
            }
            g.perform(Action::Teams);
            if scene == "teamplay" {
                g.launch(Room::Practice);
                g.perform(Action::Vote);
            }
        }
        "setup" => g.perform(Action::Setup),
        "cards" | "deployment-start" => {
            g.launch(Room::Practice);
            if scene == "cards" {
                g.perform(Action::Roster);
            }
        }
        "close" | "deploy" | "practice" | "battle" | "result" | "victory" | "replay" | "wave" => {
            g.launch(Room::Practice)
        }
        _ => panic!("Unknown ISLE_SCENE"),
    }
}

fn drive(
    mut t: ResMut<Script>,
    mut g: ResMut<Game>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
) {
    let secs = t.start.elapsed().as_secs_f32();
    assert!(secs < 65., "Bevy test timed out");
    if let Some(when) = t.capture {
        if when.elapsed().as_secs_f32() > 1.1 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let name = t.scene.clone();
    let path = t.folder.join("lan-ticket");
    if name == "host"
        && t.stage == 0
        && let Some(code) = &g.view.invite
    {
        fs::File::create_new(&path)
            .unwrap()
            .write_all(code.as_bytes())
            .unwrap();
        t.stage = 1;
    }
    if name == "guest"
        && g.session.is_none()
        && let Ok(code) = fs::read_to_string(&path)
        && code.len() > 70
    {
        g.launch(Room::Guest);
        g.session = Some(Session::join(code));
        fs::remove_file(&path).unwrap();
    }
    assert!(g.view.error.is_none(), "{:?}", g.view.error);
    let done = match name.as_str() {
        "impacts" => {
            // Loading the renderer can take longer than the first timer on
            // a cold launch. Wait for frames as well as wall time.
            t.settled_frames += 1;
            let (frames, delay) = if t.stage == 0 { (50, 3.5) } else { (5, 0.65) };
            if t.settled_frames >= frames && t.saved.elapsed().as_secs_f32() > delay {
                t.settled_frames = 0;
                if t.stage.is_multiple_of(2) {
                    let shot = TAKES[t.stage / 2];
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(t.folder.join(format!("{shot}.png"))));
                } else {
                    encounter(&mut g, t.stage / 2 + 1);
                }
                t.stage += 1;
                t.saved = Instant::now();
                if t.stage == TAKES.len() * 2 - 1 {
                    t.capture = Some(Instant::now());
                }
            }
            false
        }
        "fog" | "unshaded" => {
            // Follow the same CPU opening in both scenes. Stop at the same tick.
            let raw = g.sim.as_mut().unwrap();
            while raw.tick < (90 * HZ).min((t.stage as u32 + 1) * 60) {
                raw.bot(0);
                raw.bot(1);
                raw.step();
            }
            t.stage += 1;
            assert!(raw.tick <= 90 * HZ);
            g.sync();
            t.stage > 120 && secs > 3.
        }
        "sight" | "optics" => {
            g.cursor = Some(g.field_rect().center());
            keys.press(KeyCode::KeyC);
            secs > 2.8 && g.sight.is_some()
        }
        "formation" => {
            let field = g.field_rect();
            let t0 = t.stage.min(16) as f32 / 16.;
            let arc = vec2(
                0.64 * (t0 - 0.5),
                0.17 - 0.23 * (std::f32::consts::PI * t0).sin(),
            );
            g.cursor = Some(field.center() + arc * field.size());
            keys.press(KeyCode::KeyF);
            buttons.press(MouseButton::Right);
            t.stage += 1;
            if secs > 2.8 && t.stage > 18 {
                // The cursor has completed the arc, but releasing the mouse
                // is the only way to commit the formation.
                let count = g.formation_preview().len();
                assert!(count > 4);
                assert!(g.state().units.iter().all(|u| u.orders.is_empty()));
                println!("FORMATION {count} preview slots, no orders before release");
                true
            } else {
                false
            }
        }
        "isleridge" | "cinderhill" | "basinridge" | "icefalls" | "crownpeak" | "intact"
        | "ruins" | "skyline" | "cityruins" | "farmruins" | "streetroute" | "groveroute" => {
            secs > 2.6
        }
        "host" | "guest" => {
            if g.view.connected && t.stage < 2 && secs > 2. {
                g.perform(Action::Starter);
                t.stage = 2;
            }
            if t.stage == 2 && !g.selected.is_empty() {
                assert!(g.state().units.iter().all(|u| u.team == g.team()));
                let target = g.map().zones[5].pos;
                g.target(target, false, None);
                g.perform(Action::Vote);
                t.stage = 3;
            }
            g.state().tick > HZ * 4
        }
        "tour" => {
            if t.stage == 0 && secs > 1. {
                g.perform(Action::Setup);
                t.stage = 1;
                t.saved = Instant::now();
            }
            if t.stage > 0 && g.board != t.stage - 1 {
                g.perform(Action::Board(t.stage - 1));
            }
            if t.stage > 0 && t.saved.elapsed().as_secs_f32() > 1.4 {
                let stage = t.stage;
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(t.folder.join(format!("map-{stage}.png"))));
                if stage == maps::COUNT {
                    t.capture = Some(Instant::now());
                } else {
                    t.stage += 1;
                    t.saved = Instant::now();
                }
            }
            false
        }
        "lobby" => secs > 2.6 && g.view.invites.len() == 3,
        "diagnostics" => {
            if t.stage == 0 && secs > 0.7 {
                keys.press(KeyCode::F3);
                t.stage = 1;
            }
            secs > 3. && g.diagnostics.as_ref().is_some_and(|x| !x.is_empty())
        }
        "capital" | "farmstead" | "fields" | "endline" | "grainmills" | "crosscountry"
        | "regional" | "ranger" | "park" | "reservoir" | "spillway" | "tundra" | "grainstop"
        | "viaduct" | "throat" | "foothills" | "ironrail" | "circuit" | "canal" | "reserve"
        | "crownrail" | "westline" | "nature" | "sector" | "overview" | "convoy" | "district"
        | "street" | "woods" | "crossing" | "silos" | "grain" | "orchard" | "dairy" | "hub"
        | "mills" | "suburb" | "yard" | "rail" | "port" | "city" | "tower" | "town"
        | "exchange" | "works" | "links" | "market" | "station" | "civic" | "crown" => secs > 2.6,
        "settings" | "grove-edge" | "grove-road" | "cards" | "deployment-start" => secs > 2.6,
        "teamplay" => {
            assert_eq!(g.state().cpu.len(), 8);
            g.state().tick > HZ * 4
        }
        "menu" | "setup" | "teams" | "mapkey" | "guide" | "editor" => secs > 2.6,
        _ => {
            if t.stage == 0 && secs > 0.6 {
                keys.press(KeyCode::KeyP);
                t.stage = 1;
            }
            if t.stage == 1 && secs > 1.2 {
                assert!(!g.selected.is_empty() && g.state().tick == 0);
                assert!(g.state().units.iter().all(|u| u.team == g.team()));
                if name != "deploy" {
                    if name == "practice" {
                        let target = g.map().zones[5].pos;
                        g.target(target, false, None);
                    }
                    keys.press(KeyCode::Enter);
                }
                t.stage = 2;
            }
            if name == "deploy" {
                secs > 3.
            } else if name == "practice" {
                g.state().tick > 4 * HZ
            } else {
                if t.stage == 2 && g.state().phase == Phase::Playing {
                    let raw = g.sim.as_mut().unwrap();
                    // Sample the same fraction of a match at development and full scale.
                    let minutes = raw.regulation() / (60 * HZ);
                    let limit = if name == "wave" { 38 } else { 77 } * minutes / 10;
                    for _ in 0..6 * minutes {
                        if raw.phase != Phase::Playing {
                            break;
                        }
                        raw.bot(0);
                        raw.bot(1);
                        raw.step();
                        if raw.tick >= limit * HZ
                            && matches!(name.as_str(), "battle" | "close" | "wave")
                        {
                            break;
                        }
                    }
                    if raw.tick >= limit * HZ
                        && matches!(name.as_str(), "battle" | "close" | "wave")
                    {
                        t.stage = 3;
                        t.saved = Instant::now();
                        g.sync();
                        g.selected.clear();
                        if name == "close" {
                            let unit = g
                                .sim
                                .as_ref()
                                .unwrap()
                                .units
                                .iter()
                                .filter(|u| u.mounted.is_none() && u.owner == 0)
                                .max_by_key(|u| u.shot.map(|shot| shot.0))
                                .unwrap();
                            let (pos, id) = (unit.pos, unit.id);
                            g.perform(Action::Focus(pos));
                            g.perform(Action::Select(id));
                            g.zoom = 4.3;
                        }
                        if name == "wave" {
                            g.perform(Action::Plan);
                            g.perform(Action::Group(1));
                            let target = g.map().zones[5].pos;
                            g.target(target, false, None);
                        }
                    }
                }
                if t.stage == 2 && g.state().phase == Phase::Finished {
                    assert!(g.history.frames.len() > 10);
                    // Review the other outcome from the same finished game.
                    // Change only the staged view, never the simulation.
                    if name == "victory" && g.view.state.winner != Some(g.team()) {
                        g.sim = None;
                        g.view.state.winner = Some(g.team());
                        g.view.state.scores.swap(0, 1);
                        g.view.state.kills.swap(0, 1);
                    }
                    if name == "replay" {
                        g.perform(Action::Replay);
                        g.perform(Action::Seek(65));
                    }
                    t.stage = 3;
                    t.saved = Instant::now();
                }
                t.stage == 3 && t.saved.elapsed().as_secs_f32() > 1.3
            }
        }
    };
    if done {
        let s = g.state();
        println!(
            "PLAYTEST {name} {:?} tick={} score={:?} units={} kills={:?} path={:?}",
            s.phase,
            s.tick,
            s.scores,
            s.units.len(),
            s.kills,
            g.view.path
        );
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(t.folder.join(format!("{name}.png"))));
        t.capture = Some(Instant::now());
    }
}

// Freeze the same discharge across zoom levels and outcomes. Live combat
// and sight checks are covered separately by the rules and network tests.
const TAKES: [&str; 10] = [
    "miss",
    "glance",
    "penetration",
    "destroyed",
    "hidden",
    "airborne",
    "sector-hit",
    "overview-hit",
    "commander",
    "reduced",
];

fn encounter(g: &mut Game, index: usize) {
    use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
    let take = TAKES[index];
    let kind = |id: &str| catalog().units.iter().position(|u| u.id == id).unwrap();
    let target_kind = match take {
        "airborne" => "vanguard_raven_aa",
        "commander" => "sdf_bastion_commander",
        _ => "vanguard_hunter_tank",
    };
    let centre = [ROAD_X, 0.];
    let hidden = matches!(take, "hidden" | "commander");
    let mut target = Unit {
        id: 2,
        kind: kind(target_kind),
        owner: usize::from(!hidden),
        team: usize::from(!hidden),
        pos: [centre[0] + 86., centre[1]],
        heading: std::f32::consts::PI,
        morale: 100.,
        ..default()
    };
    target.hp = catalog().units[target.kind].hp * 0.75;
    let mut gun = Unit {
        id: 1,
        kind: kind(if take == "airborne" {
            "sdf_skysweeper"
        } else {
            "sdf_bastion_mbt"
        }),
        pos: [centre[0] - 86., centre[1]],
        morale: 100.,
        ..default()
    };
    gun.hp = catalog().units[gun.kind].hp;
    let outcome = match take {
        "miss" => Outcome::Miss,
        "glance" => Outcome::Glance,
        "destroyed" | "overview-hit" => Outcome::Destroyed,
        _ => Outcome::Penetration,
    };
    let state = &mut g.view.state;
    state.units.clear();
    state.combat = vec![CombatEvent {
        id: 1,
        tick: state.tick,
        source: (!hidden).then(|| Launch {
            unit: CombatUnit::from(&gun),
            slot: 0,
        }),
        impact: Some(Impact {
            pos: target.pos,
            unit: Some(CombatUnit::from(&target)),
            outcome,
        }),
    }];
    if !hidden {
        state.units.push(gun);
    }
    if outcome != Outcome::Destroyed {
        state.units.push(target);
    }
    g.feedback = default();
    g.feedback.update(state, 0, 0.);
    g.feedback.active[0].age = 0.032;
    g.settings.reduced_flashes = take == "reduced";
    g.zoom = match take {
        "sector-hit" => g.zoom_for_width(2700.),
        "overview-hit" => 1.,
        _ => g.zoom_for_width(300.),
    };
    g.focus_point(centre);
}
