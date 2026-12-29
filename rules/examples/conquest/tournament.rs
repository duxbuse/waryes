//! Mirrored games, resumable completed rows and deterministic schedule order.
use super::*;
use isle_rules::catalog::UnitType;
use session::Spec;
use std::{
    collections::{BTreeMap, HashSet},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(default)]
    map: usize,
    seeds: Vec<u32>,
    workers: Option<usize>,
    decks: Option<Vec<Value>>,
    resume: Option<String>,
}

#[derive(Default)]
struct Record {
    wins: u32,
    played: u32,
}
impl Record {
    fn summary(&self, id: &str) -> Value {
        json!({"deck":id,"wins":self.wins,"played":self.played,
            "winRate":(1000.*self.wins as f64/self.played as f64).round()/10.,
            "belowFloor":self.wins*100<self.played*33})
    }
}

#[derive(Clone, Copy)]
struct Pair {
    seed: u32,
    west: usize,
    east: usize,
}

fn schedule(seeds: &[u32], count: usize) -> Vec<Pair> {
    let mut jobs = Vec::new();
    for &seed in seeds {
        for west in 0..count {
            for east in 0..count {
                if west != east {
                    jobs.push(Pair { seed, west, east });
                }
            }
        }
    }
    jobs
}

// The revision detects stale data, including custom decks with an unchanged ID.
fn revision(map: usize, decks: &[Deck]) -> String {
    revision_for(map, decks, &catalog().units)
}

fn revision_for(map: usize, decks: &[Deck], units: &[UnitType]) -> String {
    let speeds: Vec<_> = units
        .iter()
        .map(|u| {
            (
                &u.id,
                u.road_mps(),
                u.field_mps(),
                [0, 1, 2].map(|rank| (u.acceleration(rank), u.braking(rank))),
                u.turn_deg_per_sec,
                u.turret_deg_per_sec,
                u.tracked(),
                u.min_turn_radius_m(),
            )
        })
        .collect();
    let bytes = serde_json::to_vec(&(
        env!("CARGO_PKG_VERSION"),
        "building-tiers-v55",
        isle_rules::REGULATION_MINUTES,
        isle_rules::VICTORY_POINTS,
        map,
        maps::get(map).size,
        speeds,
        decks,
    ))
    .unwrap();
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

fn check(report: &Value, job: Pair, map: usize, decks: &[Deck], stamp: &str) -> Result<(), String> {
    if report["type"] != "match_completed"
        || report["finished"] != true
        || report["seed"] != job.seed
        || report["map"] != map
        || report["revision"] != stamp
        || report["invalidPositionTicks"] != 0
        || report["player"]["deck"] != decks[job.west].id
        || report["enemy"]["deck"] != decks[job.east].id
        || !matches!(
            report["outcome"].as_str(),
            Some("player" | "enemy" | "draw")
        )
    {
        return Err("Unfinished, invalid or mismatched tournament row".into());
    }
    Ok(())
}

pub(super) fn run(input: Value, emit: &mut impl FnMut(Value)) -> Reply {
    let request: Request = parse(input)?;
    let map = request.map;
    if map >= maps::COUNT {
        return Err("Unknown map".into());
    }
    let workers = request.workers.unwrap_or(4);
    let decks = match request.decks {
        Some(values) => values.iter().map(deck).collect::<Result<Vec<_>, _>>()?,
        None => catalog().starters.clone(),
    };
    let count = decks.len();
    if count < 2 || decks.iter().map(|d| &d.id).collect::<HashSet<_>>().len() != count {
        return Err("Supply at least two distinct decks".into());
    }
    if workers == 0
        || request.seeds.is_empty()
        || request.seeds.iter().collect::<HashSet<_>>().len() != request.seeds.len()
        || request
            .seeds
            .len()
            .saturating_mul(count)
            .saturating_mul(count - 1)
            > 100_000
    {
        return Err("Supply unique seeds and positive workers. Limit 100000 matches.".into());
    }
    let jobs = schedule(&request.seeds, count);
    let stamp = revision(map, &decks);
    let mut resumed = 0;
    let mut records = (0..count).map(|_| Record::default()).collect::<Vec<_>>();
    let mut consume = |index: usize, mut row: Value| -> Result<(), String> {
        let job = *jobs.get(index).ok_or("Too many saved rows")?;
        check(&row, job, map, &decks, &stamp)?;
        for (id, side) in [(job.west, "player"), (job.east, "enemy")] {
            records[id].played += 1;
            records[id].wins += u32::from(row["outcome"] == side);
        }
        row.as_object_mut().unwrap().remove("requestId");
        emit(row);
        Ok(())
    };
    if let Some(path) = request.resume {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        for line in io::BufReader::new(file).lines() {
            let text = line.map_err(|e| e.to_string())?;
            if text.trim().is_empty() {
                continue;
            }
            let row: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if row["type"] == "tournament_completed" || row["type"] == "session_ended" {
                continue;
            }
            consume(resumed, row)?;
            resumed += 1;
        }
    }

    let workers = workers
        .min(jobs.len() - resumed)
        .min(thread::available_parallelism().map_or(1, usize::from));
    let queue = AtomicUsize::new(resumed);
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| -> Result<(), String> {
        for _ in 0..workers {
            let (tx, queue, jobs, decks, stamp) = (tx.clone(), &queue, &jobs, &decks, &stamp);
            scope.spawn(move || {
                loop {
                    let index = queue.fetch_add(1, Ordering::Relaxed);
                    let Some(&job) = jobs.get(index) else {
                        break;
                    };
                    let spec = Spec {
                        map,
                        seed: job.seed,
                        level: [1, 1],
                        decks: [decks[job.west].clone(), decks[job.east].clone()],
                    };
                    let row = spec.play(job.seed, None).map(|mut value| {
                        value["revision"] = json!(stamp);
                        value
                    });
                    if tx.send((index, row)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut pending = BTreeMap::new();
        let mut next = resumed;
        for (i, row) in rx {
            pending.insert(i, row?);
            while let Some(value) = pending.remove(&next) {
                consume(next, value)?;
                next += 1;
            }
        }
        if next != jobs.len() {
            return Err("Tournament incomplete".into());
        }
        Ok(())
    })?;
    let table = records
        .iter()
        .zip(&decks)
        .map(|(record, d)| record.summary(&d.id))
        .collect::<Vec<_>>();
    Ok(
        json!({"type":"tournament_completed","matches":jobs.len(),"map":map,"workers":workers,"resumed":resumed,"standings":table}),
    )
}

#[test]
fn round_robin_has_all_pairs_and_an_exact_floor() {
    let jobs = schedule(&[45, 1700], 8);
    assert_eq!(jobs.len(), 112);
    assert!(jobs.iter().all(|p| {
        jobs.iter()
            .any(|q| p.seed == q.seed && p.west == q.east && q.west == p.east)
    }));
    for (wins, flag) in [(32, true), (33, false)] {
        assert_eq!(
            Record { wins, played: 100 }.summary("x")["belowFloor"],
            flag
        );
    }
}

#[test]
fn changing_acceleration_or_braking_invalidates_tournament_results() {
    let mut unit = catalog()
        .units
        .iter()
        .find(|u| u.tracked())
        .unwrap()
        .clone();
    let stamp = |u: &UnitType| revision_for(0, &[], std::slice::from_ref(u));
    let original = stamp(&unit);
    let acceleration = unit.acceleration_mps2;
    unit.acceleration_mps2 += 1.;
    assert_ne!(stamp(&unit), original);
    unit.acceleration_mps2 = acceleration;
    unit.braking_mps2 += 1.;
    assert_ne!(stamp(&unit), original);
}

#[test]
fn resume_rejects_a_changed_deck_even_when_its_id_is_unchanged() {
    let mut decks = catalog().starters[..2].to_vec();
    decks[0].id = "custom".into();
    let job = schedule(&[45], decks.len())[0];
    let row = json!({
        "type": "match_completed", "finished": true, "map": 0, "seed": job.seed,
        "player": {"deck": decks[job.west].id}, "enemy": {"deck": decks[job.east].id},
        "outcome": "player", "invalidPositionTicks": 0, "revision": revision(0, &decks)
    });
    check(&row, job, 0, &decks, &revision(0, &decks)).unwrap();
    decks[0].cards.pop().unwrap();
    assert!(check(&row, job, 0, &decks, &revision(0, &decks)).is_err());
}
