//! Time the real AI and fixed simulation on an authored board. No rendering,
//! serialization, network IO or map construction in these measurements.
use super::*;
use std::{hint::black_box, time::Instant};

fn median(values: &mut [u128]) -> f64 {
    values.sort_unstable();
    values[values.len() / 2] as f64 / 1_000_000.
}

pub(super) fn run(input: Value) -> Reply {
    #[derive(Deserialize, Default)]
    #[serde(default, deny_unknown_fields)]
    struct Request {
        map: usize,
        local: bool,
    }
    let Request { map, local } = parse(input)?;
    let spec = session::Spec::new(&Options {
        map,
        ..Default::default()
    })?;
    let mut game = spec.begin(42, "ai-vs-ai")?;
    let mut samples = Vec::new();
    // Discard the warm-up batch, then measure five 300-tick batches.
    for batch in 0..6 {
        let mut ticks = Vec::new();
        let mut filtered = Vec::new();
        let mut sight = Vec::new();
        let mut clear = 0;
        for _ in 0..300 {
            let start = Instant::now();
            game.step();
            ticks.push(start.elapsed().as_nanos());
            let state = &game.state;
            let board = state.map();
            if !local {
                let start = Instant::now();
                black_box(state.for_seat(1));
                filtered.push(start.elapsed().as_nanos());
            }
            let n = state.units.len();
            if n == 0 {
                return Err("Empty benchmark game".into());
            }
            let start = Instant::now();
            for i in 0..128 {
                let from = state.units[i % n].pos;
                let to = state.units[(i + n / 2) % n].pos;
                if board.clear_sight_with(from, to, |id| state.buildings[id] > 0.) {
                    clear += 1;
                }
            }
            sight.push(start.elapsed().as_nanos());
        }
        if batch > 0 {
            let bytes = serde_json::to_vec(&game.state).map_err(|e| e.to_string())?;
            let checksum = bytes.into_iter().fold(0x811c9dc5u32, |a, b| {
                (a ^ u32::from(b)).wrapping_mul(0x01000193)
            });
            samples.push(json!({"tick":game.state.tick,"tickMs":median(&mut ticks),"filteredMs":(!local).then(||median(&mut filtered)),
                  "visibility128Ms":median(&mut sight),"visible":clear,"checksum":checksum}));
        }
    }
    Ok(json!({"type":"benchmark_completed","map":map,"local":local,"samples":samples}))
}
