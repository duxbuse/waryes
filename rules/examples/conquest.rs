//! Command-line driver for Stellar Siege. Every job uses
//! isle_rules, including local AI, card validation and filtered snapshots.
use isle_rules::{
    Action, HZ, Order, Phase, Point, START_CREDITS, State,
    catalog::{Deck, catalog},
    maps,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env,
    fs::OpenOptions,
    io::{self, BufRead, Write},
    path::Path,
    process::ExitCode,
};

#[path = "conquest/benchmark.rs"]
mod benchmark;
#[path = "conquest/session.rs"]
mod session;
#[cfg(test)]
#[path = "conquest/tests.rs"]
mod tests;
#[path = "conquest/tournament.rs"]
mod tournament;

use session::Session;
type Reply = Result<Value, String>;

const HELP: &str = r#"Stellar Siege · headless mode
From the repository root run cargo run --locked --release --example conquest -- --help
Send one JSON object per line. Use --record orders.ndjson to save inputs to a
new file. Replay with the same executable and < orders.ndjson. A requestId
string is echoed on each matching line. Standalone jobs preserve open sessions.

{"action":"catalog"}
{"action":"validate_maps"}
{"action":"benchmark","map":0,"local":true}
{"action":"start_session","map":0,"mode":"two-agent"}
{"action":"command","command":{"type":6,"unitIds":[1]}}
{"action":"command","command":{"type":14,"cardIndex":0,"unitIds":["0"],"moveType":"fast"}}
{"action":"step","ticks":60}
{"action":"snapshot","playerId":"enemy"}
{"action":"run_match","map":0,"seed":45,"ticks":600,"playerDifficulty":"Easy","enemyDifficulty":"Hard"}
{"action":"tournament","map":0,"seeds":[45,1700],"workers":4,"decks":[0,4]}
{"action":"quit"}

map selects a fixed board by zero-based index. Seed controls simulation draws.
The default seed is map + 1. Decks accept zero-based starter indices, string
IDs or validated Armoury deck objects with unique IDs. Defaults use the first
starter of each faction. Difficulty options are {levels}. A run_match without a
tick budget plays to completion. Set count for consecutive seeds.
Benchmark reports median simulation and 128 sight-check times for five batches
of 300 ticks. Set local false to also time filtering a remote player's view.

Sessions use the AI opening planner for CPU seats and the starter plan for
human seats, then begin at tick 1. Modes are agent-vs-ai
(default), two-agent or ai-vs-ai. Send playerId player or enemy (default player).
A command applies before the next step. Unit and building IDs accept numeric
strings or integers. Use command.type with unitIds, targetX and targetZ,
targetUnitId, buildingId, cardIndex, value and queue where applicable.
1 Move, 2 FastMove, 3 Reverse, 4 Attack, 5 Move (legacy), 6 Stop, 7 Garrison,
8 Ungarrison, 10 Mount, 11 Unload, 12 DigIn, 13 SetReturnFireOnly,
14 QueueReinforcement, 15 SellTransport, 16 Evacuate, 17 Relaunch (aircraftId from
hangar, targetX, targetZ and optional gate), 18 SendTrain, 19 RefundTrain,
20 SetCounterBattery (value true or false), 21 AttackGround (targetX, targetZ),
22 Resupply (targetUnitId).
Alternatively supply a native order
in the order field, for example {"action":"command","order":"Forfeit"}.

Type 14 takes cardIndex or unitType (first matching card in stock). Set gate
or unitIds to a single zero-based entry index on your side. With targetX and
targetZ the gate defaults to nearest. Without a target, the unit stays by the
selected gate. With rail set to true, specify a destination and omit the gate.
Book up to {capacity} units and use 18 to send them or 19 to refund the entire load.
The moveType options are normal (default), fast and reverse. Legacy attack means normal.

A tournament runs every ordered pairing at Medium difficulty on a fixed map.
Omit decks for all starters. Save stdout and use resume with that file
to continue an interrupted tournament. Exit 1 flags a win rate below 33% or
map validation issues. Exit 2 indicates an invalid request or file error."#;

fn help() -> String {
    HELP.replace("{capacity}", &isle_rules::TRAIN_CAPACITY.to_string())
        .replace("{levels}", &isle_rules::DIFFICULTIES.join(", "))
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Options {
    map: usize,
    seed: Option<u32>,
    player_deck: Option<Value>,
    enemy_deck: Option<Value>,
    difficulty: Option<String>,
    player_difficulty: Option<String>,
    enemy_difficulty: Option<String>,
    mode: Option<String>,
    ticks: Option<u32>,
    count: Option<u32>,
}

fn parse<T: serde::de::DeserializeOwned>(input: Value) -> Result<T, String> {
    serde_json::from_value(input).map_err(|e| e.to_string())
}

fn deck(choice: &Value) -> Result<Deck, String> {
    let starters = &catalog().starters;
    if choice.is_object() {
        let custom = Deck::from_saved(choice.clone())?;
        if starters.iter().any(|s| s.id == custom.id) || custom.id == "default_deck" {
            return Err("Reserved deck ID".into());
        }
        return Ok(custom);
    }
    let selected = if let Some(id) = choice.as_str() {
        if id == "default_deck" {
            starters.first()
        } else {
            starters.iter().find(|d| d.id == id)
        }
    } else {
        choice.as_u64().and_then(|i| starters.get(i as usize))
    };
    selected.cloned().ok_or("Unknown starter deck".into())
}

fn capture_zones(map: &maps::Map, center: impl Fn(Point) -> Point) -> Vec<Value> {
    map.zones
        .iter()
        .enumerate()
        .map(|(id, z)| {
            let [x, z_coord] = center(z.pos);
            json!({"id":id,"name":z.name,
        "x":x,"z":z_coord,"objectiveX":z.objective[0],"objectiveZ":z.objective[1],
        "width":z.size[0],"height":z.size[1],"pointsPerTick":z.points})
        })
        .collect()
}

fn map_info(i: usize) -> Value {
    let map = maps::get(i);
    let zones = capture_zones(map, |p| p);
    let buildings = map
        .buildings
        .iter()
        .enumerate()
        .map(|(id, b)| json!({"id":id,"pos":b.pos,"size":b.size}))
        .collect::<Vec<_>>();
    // Keep integral JSON values for existing clients and retain fractional intervals.
    let period = isle_rules::SCORE_TICKS;
    let seconds = if period.is_multiple_of(HZ) {
        json!(period / HZ)
    } else {
        json!(period as f64 / HZ as f64)
    };
    json!({"id":i,"name":map.name,"description":map.description,"width":map.size,"height":map.size,
        "regulationSeconds":isle_rules::REGULATION_MINUTES * 60,"victoryPoints":isle_rules::VICTORY_POINTS,
        "captureZones":zones,"tickSeconds":seconds,"entries":map.entries,"buildings":buildings})
}

fn validate_map(id: usize) -> Value {
    let map = maps::get(id);
    let mut issues = Vec::new();
    if map.size != maps::PLAYABLE_SIZE as f32 {
        issues.push(format!(
            "Playable maps must be {} km wide",
            maps::PLAYABLE_SIZE / 1000
        ));
    }
    if !(6..=12).contains(&map.zones.len()) {
        issues.push("Expected six to twelve objectives".to_owned());
    }
    let mut routes = 0;
    for (team, gates) in map.entries.iter().enumerate() {
        if gates.is_empty() {
            issues.push(format!("No gates for team {team}"));
        }
        for (gate, &point) in gates.iter().enumerate() {
            for zone in map.zones.iter() {
                for (mode, fast) in [("normal", false), ("fast", true)] {
                    routes += 1;
                    if map.route(point, zone.pos, fast).last() != Some(&zone.pos) {
                        issues.push(format!(
                            "No {mode} route from team {team} gate {gate} to {}",
                            zone.name
                        ));
                    }
                }
            }
        }
    }
    let roads = map.road_survey();
    if roads.components != 1 {
        issues.push(format!("Found {} separate road networks", roads.components));
    }
    for line in roads.blocked {
        issues.push(format!("Blocked road at {line:?}"));
    }
    for point in roads.unexpected_ends {
        issues.push(format!("Unconnected road end at {point:?}"));
    }
    let survey = map.ground_survey();
    if let Some(point) = survey.first_detached {
        issues.push(format!(
            "{} land samples detached from team 0 gate 0, first at {point:?}",
            survey.detached_land
        ));
    }
    json!({
        "map":id, "name":map.name, "width":map.size,
        "roadSegmentsChecked":roads.segments, "roadComponents":roads.components,
        "zones":map.zones.len(), "buildings":map.buildings.len(), "garrisons":map.site_count(),
        "routesChecked":routes, "landSamples":survey.land, "waterSamples":survey.water, "obstacleSamples":survey.solid,
        "detachedLandSamples":survey.detached_land, "issues":issues
    })
}

fn validate_maps() -> Value {
    let reports = (0..maps::COUNT).map(validate_map).collect::<Vec<_>>();
    json!({"type":"maps_validated","reports":reports})
}

fn dispatch(
    session: &mut Option<Session>,
    mut input: Value,
    emit: &mut impl FnMut(Value),
) -> Reply {
    let fields = input.as_object_mut().ok_or("Expected a JSON object")?;
    let action = fields.remove("action").ok_or("Missing action")?;
    match action.as_str() {
        Some("help") => Ok(json!({"type":"help","help":help()})),
        Some("quit") => Ok(json!({"type":"session_ended"})),
        Some("catalog") => Ok(
            json!({"type":"catalog","maps":(0..maps::COUNT).map(map_info).collect::<Vec<_>>(),
            "decks":catalog().starters.iter().map(Deck::to_saved).collect::<Vec<_>>()}),
        ),
        Some("validate_maps") if fields.is_empty() => Ok(validate_maps()),
        Some("benchmark") => benchmark::run(input),
        Some("tournament") => tournament::run(input, emit),
        Some("run_match") => {
            let settings: Options = parse(input)?;
            if settings.mode.is_some() {
                return Err("run_match plays both sides automatically".into());
            }
            let count = settings.count.unwrap_or(1);
            if !(1..=10000).contains(&count) {
                return Err("count must be between 1 and 10000".into());
            }
            let spec = session::Spec::new(&settings)?;
            let mut outcomes = std::collections::BTreeMap::new();
            let last = spec
                .seed
                .checked_add(count - 1)
                .ok_or("Seed range overflow")?;
            for seed in spec.seed..=last {
                let report = spec.play(seed, settings.ticks)?;
                if count == 1 {
                    return Ok(report);
                }
                *outcomes
                    .entry(report["outcome"].as_str().unwrap().to_owned())
                    .or_insert(0) += 1;
                emit(report);
            }
            Ok(json!({"type":"batch_completed","outcomes":outcomes}))
        }
        Some("start_session") => {
            let settings: Options = parse(input)?;
            if settings.ticks.is_some() || settings.count.is_some() {
                return Err("Use step to advance the session".into());
            }
            let spec = session::Spec::new(&settings)?;
            let mut game =
                spec.begin(spec.seed, settings.mode.as_deref().unwrap_or("agent-vs-ai"))?;
            game.step();
            let started = game.started();
            *session = Some(game);
            Ok(started)
        }
        Some(action @ ("step" | "snapshot" | "command")) => session
            .as_mut()
            .ok_or("Start a session first")?
            .handle(action, input),
        _ => Err("Unknown action or unsupported options. Use --help.".into()),
    }
}

fn recording(path: &str) -> io::Result<std::fs::File> {
    let file = Path::new(path);
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    if !parent.starts_with(env::current_dir()?) {
        return Err(io::Error::other(
            "Record inside the current working directory",
        ));
    }
    let name = file
        .file_name()
        .ok_or_else(|| io::Error::other("Expected a recording filename"))?;
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.create_new(true).write(true).open(parent.join(name))
}

fn run() -> io::Result<u8> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let mut record = match args.as_slice() {
        [] => None,
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{}", help());
            return Ok(0);
        }
        [flag, path] if flag == "--record" => Some(recording(path)?),
        _ => return Err(io::Error::other("Expected --help or --record FILE")),
    };
    let mut session = None;
    let mut status = 0;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(file) = &mut record {
            writeln!(file, "{line}")?;
        }
        let mut input = serde_json::from_str::<Value>(&line).unwrap_or_default();
        let id = input.as_object_mut().and_then(|o| o.remove("requestId"));
        let mut emit = |mut response: Value| {
            if let Some(Value::String(id)) = &id {
                response["requestId"] = json!(id);
            }
            println!("{response}");
        };
        match dispatch(&mut session, input, &mut emit) {
            Ok(value) => {
                let quit = value["type"] == "session_ended";
                if value["standings"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["belowFloor"] == true))
                    || value["reports"].as_array().is_some_and(|rows| {
                        rows.iter()
                            .any(|r| r["issues"].as_array().is_some_and(|a| !a.is_empty()))
                    })
                {
                    status = status.max(1);
                }
                emit(value);
                if quit {
                    break;
                }
            }
            Err(message) => {
                status = 2;
                emit(json!({"type":"action_rejected","message":message}));
            }
        }
    }
    Ok(status)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
