//! Desktop smoke test. Compiled out of normal Linux binaries.
use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::{fs, io::Write, path::PathBuf, time::Instant};

#[derive(Resource)]
struct Script {
    scene: String,
    folder: PathBuf,
    start: Instant,
    capture: Option<Instant>,
    stage: usize,
    saved: Instant,
}

pub fn install(app: &mut App) {
    let Ok(scene) = std::env::var("ISLE_SCENE") else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("ISLE_SHOTS").expect("ISLE_SHOTS"));
    let mut g = app.world_mut().resource_mut::<Game>();
    if std::env::var_os("ISLE_TALL").is_some() {
        g.size = vec2(1280., 1280. * 1545. / 1265.);
    }
    match scene.as_str() {
        "tour" | "menu" | "guest" => {}
        "capital" | "farmstead" | "fields" | "endline" | "grainmills" | "crosscountry"
        | "regional" | "ranger" | "park" | "reservoir" | "spillway" | "tundra" | "grainstop"
        | "viaduct" | "throat" | "foothills" | "ironrail" | "circuit" | "canal" | "reserve"
        | "crownrail" | "westline" | "nature" | "sector" | "overview" | "convoy" | "district"
        | "street" | "woods" | "crossing" | "silos" | "grain" | "orchard" | "dairy" | "hub"
        | "mills" | "suburb" | "yard" | "rail" | "port" | "city" | "tower" | "town"
        | "exchange" | "works" | "links" | "market" | "station" | "civic" | "crown" => {
            g.board = match scene.as_str() {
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
            if let Some((point, width)) = match scene.as_str() {
                "capital" => Some(([29000., -4000.], 11500.)),
                "farmstead" => Some(([-25206.596, -21948.527], 480.)),
                "grainmills" => Some(([-23735.037, -23247.629], 520.)),
                "fields" => Some(([-25000., -20000.], 8000.)),
                "endline" => Some(([-16600., -49925.], 1050.)),
                "district" => Some(([-4000., -4000.], 4600.)),
                "street" => Some(([-4000., -4000.], 580.)),
                "town" => Some(([-3000., -3000.], 2300.)),
                "links" => Some(([-30000., -23500.], 21000.)),
                "crosscountry" => Some(([-25600., -19100.], 10500.)),
                "regional" => Some(([-28200., 2300.], 15500.)),
                "reservoir" => Some(([-26000., 1000.], 4200.)),
                "spillway" => Some(([-26000., 1780.], 1080.)),
                "ranger" => Some(([-24000., -38000.], 360.)),
                "park" => Some(([-24000., -38000.], 18500.)),
                "reserve" => Some(([42000., 8000.], 11200.)),
                "nature" => Some(([-22000., 40000.], 560.)),
                "tundra" => Some(([-40000., -40000.], 425.)),
                "grainstop" => Some(([-25120., -19025.], 1030.)),
                "throat" => Some(([-27480., 4872.], 680.)),
                "viaduct" => Some(([-10000., -1700.], 580.)),
                "westline" => Some(([-9750., -1700.], 15500.)),
                "circuit" => Some(([0., 3000.], 90000.)),
                "canal" => Some(([-12000., -21200.], 26000.)),
                "ironrail" => Some(([500., 0.], 27000.)),
                "foothills" => Some(([0., -29200.], 32500.)),
                "crownrail" => Some(([0., 0.], 28000.)),
                "silos" => Some(([-25240., -20000.], 520.)),
                "grain" => Some(([-25000., -20000.], 3200.)),
                "orchard" => Some(([-29000., -17000.], 3200.)),
                "dairy" => Some(([25000., 20000.], 3200.)),
                "hub" => Some(([3000., -23000.], 3200.)),
                "city" => Some(([-3750., 3750.], 9600.)),
                "suburb" => Some(([-21250., 7500.], 3200.)),
                "tower" => Some(([-3290., -20460.], 960.)),
                "rail" => Some(([-3403., -19258.], 690.)),
                "yard" => Some(([-7630., -2105.], 920.)),
                "mills" => Some(([-8900., -2550.], 1200.)),
                "port" => Some(([-20570., 10898.], 1350.)),
                "exchange" => Some(([-3000., -20000.], 3200.)),
                "civic" => Some(([-3290., -20224.], 800.)),
                "station" => Some(([-2463., -20224.], 740.)),
                "works" => Some(([-8000., -3000.], 3900.)),
                "market" => Some(([4000., 15000.], 1980.)),
                "crown" => Some(([-6500., 6000.], 32000.)),
                "woods" => Some(([-40000., -36000.], 540.)),
                "crossing" => Some(([0., -4000.], 4000.)),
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
            g.focus_point([-4830., -4100.]);
        }
        "streetroute" | "groveroute" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            let centre = if scene == "streetroute" {
                vec2(-4000., -3996.)
            } else {
                vec2(-24000., -38300.)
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
            let (id, point, width) = match scene.as_str() {
                "isleridge" => (0, [-33500., -37200.], 55000.),
                "cinderhill" => (1, [-36300., -36900.], 52000.),
                "basinridge" => (2, [-29800., -17800.], 62000.),
                "icefalls" => (3, [-23400., -34400.], 72000.),
                "crownpeak" => (4, [34000., 16900.], 60000.),
                "skyline" | "cityruins" => (0, [29000., -4000.], 1650.),
                "farmruins" => (0, [-25206.596, -21948.527], 480.),
                _ => (0, [-4000., -4000.], 1100.),
            };
            g.board = id;
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.perform(Action::Clear);
            if scene.ends_with("ruins") {
                // The farmstead is part of Barley Cross, two kilometres
                // from the camera. Only its parent district owns HP.
                let town = if scene == "farmruins" {
                    [-25000., -20000.]
                } else {
                    point
                };
                let site = g
                    .map()
                    .buildings
                    .iter()
                    .position(|b| b.pos == town)
                    .unwrap();
                g.sim.as_mut().unwrap().buildings[site] = 0.;
                g.sync();
            }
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
            g.focus_point([-35000., 0.]);
        }
        "formation" => {
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.zoom = g.zoom_for_width(1900.);
            g.focus_point([-25120., -19025.]);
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
        "mapkey" => g.perform(Action::Guide(Some(6))),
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
        "close" | "deploy" | "practice" | "battle" | "result" | "replay" | "wave" => {
            g.launch(Room::Practice)
        }
        _ => panic!("Unknown ISLE_SCENE"),
    }
    app.insert_resource(Script {
        scene,
        folder,
        start: Instant::now(),
        capture: None,
        stage: 0,
        saved: Instant::now(),
    })
    .add_systems(Update, drive.after(refresh).before(controls::input));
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
        "settings" => secs > 2.6,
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
                                .state()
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
