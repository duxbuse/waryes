use super::*;

#[test]
fn validation_checks_every_gate_mode_and_terrain_cell() {
    let reply = dispatch(&mut None, json!({"action":"validate_maps"}), &mut |_| {}).unwrap();
    let reports = reply["reports"].as_array().unwrap();
    assert_eq!(reports.len(), maps::COUNT);
    for (id, report) in reports.iter().enumerate() {
        let map = maps::get(id);
        let gates = map.entries.iter().flatten().count();
        assert_eq!(report["routesChecked"], gates * map.zones.len() * 2);
        let streets = map
            .town_streets
            .iter()
            .map(|s| s.segments().count())
            .sum::<usize>();
        let airfield = if id == maps::airfield::BOARD {
            1 + maps::airfield::taxiways().count()
        } else {
            0
        };
        assert_eq!(
            report["roadSegmentsChecked"],
            map.roads.len()
                + map.secondary_roads.len()
                + streets
                + 2 * map.plant_lanes().len()
                + airfield
        );
        assert_eq!(report["roadComponents"], 1);
        let land = report["landSamples"].as_u64().unwrap();
        let water = report["waterSamples"].as_u64().unwrap();
        let obstacles = report["obstacleSamples"].as_u64().unwrap();
        assert!(obstacles > 0 && land > obstacles);
        assert_eq!(land + water + obstacles, 200 * 200);
        assert_eq!(report["detachedLandSamples"], 0, "{report}");
        assert_eq!(report["issues"], json!([]), "{report}");
    }
}

#[test]
fn tiny_match_uses_the_game_clock_and_tick_budget() {
    let reply = dispatch(
        &mut None,
        json!({"action":"run_match","ticks":60}),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(reply["ticks"], 60);
    assert_eq!(reply["outcome"], "budget");
    assert_eq!(reply["map"], 0);
}

#[test]
fn two_identical_sessions_have_the_same_filtered_replies() {
    let run = || {
        let mut session = None;
        let mut submit = |input| dispatch(&mut session, input, &mut |_| {});
        let start = submit(json!({"action":"start_session","mode":"two-agent","seed":45})).unwrap();
        let id = start["snapshot"]["units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["mounted"].is_null() && u["team"] == 0)
            .unwrap()["id"]
            .clone();
        assert!(
            submit(
                json!({"action":"command","playerId":"enemy","command":{"type":6,"unitIds":[id]}})
            )
            .is_err()
        );
        assert!(
            submit(json!({"action":"command","command":{"type":6,"unitIds":[id],"tick":0}}))
                .is_err()
        );
        submit(json!({"action":"command","command":{"type":6,"unitIds":[id]}})).unwrap();
        let step = submit(json!({"action":"step","ticks":180})).unwrap();
        assert_eq!(step["tick"], 181);
        let view = submit(json!({"action":"snapshot"})).unwrap();
        assert_eq!(step["snapshot"], view);
        view
    };
    assert_eq!(run(), run());
}

#[test]
fn malformed_job_does_not_replace_an_open_session() {
    let mut session = None;
    let mut submit = |input| dispatch(&mut session, input, &mut |_| {});
    submit(json!({"action":"start_session"})).unwrap();
    assert!(submit(json!({"action":"start_session","map":5})).is_err());
    assert!(submit(json!({"action":"run_match","playerDeck":"missing"})).is_err());
    assert!(submit(json!({"action":"snapshot","playerId":"enemy"})).is_err());
    assert_eq!(submit(json!({"action":"snapshot"})).unwrap()["tick"], 1);
}

#[test]
fn cpu_openings_match_in_game_lobby_planner() {
    let mut state = State::default();
    state.rng = 45;
    state.bot(0);
    state.bot(1);
    let session = session::Spec::new(&Options::default())
        .unwrap()
        .begin(45, "ai-vs-ai")
        .unwrap();
    assert_eq!(session.state.credits, state.credits);
    assert_eq!(session.state.remaining, state.remaining);
    assert_eq!(session.state.rng, state.rng);
}

#[test]
fn benchmark_skips_warmup_and_exercises_filtered_views() {
    let result = dispatch(
        &mut None,
        json!({"action":"benchmark", "local":false}),
        &mut |_| {},
    )
    .unwrap();
    let samples = result["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 5);
    assert_eq!(samples.first().unwrap()["tick"], 600);
    assert_eq!(samples.last().unwrap()["tick"], 1800);
    assert!(
        samples
            .iter()
            .all(|s| s["filteredMs"].is_number() && s["visibility128Ms"].is_number())
    );
}

#[test]
fn reinforcement_acknowledges_gate_and_movement_before_spending() {
    let mut game = session::Spec::new(&Options::default())
        .unwrap()
        .begin(45, "two-agent")
        .unwrap();
    // The starter can spend different amounts as its roster changes.
    let card = game.state.decks[0].cards[0];
    game.state.credits[0] = 2 * card.cost();
    let initial = game.state.clone();
    let unit = &catalog().units[card.unit].id;
    let gate = initial.map().entries[0].len() - 1;
    let [x, z] = initial.map().entries[0][0];
    let submit = |game: &mut Session, raw: Value| game.handle("command", json!({"command":raw}));
    for bad in [
        json!({"moveType":"fly"}),
        json!({"gate":gate+1}),
        json!({"unitType":"not a unit"}),
        json!({"unitIds":[0,1]}),
        json!({"targetZ":null}),
    ] {
        let mut c = json!({"type":14,"cardIndex":0,"targetX":x,"targetZ":z});
        c.as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        assert!(submit(&mut game, c).is_err());
        assert_eq!(game.state, initial);
    }
    submit(&mut game,json!({"type":14,"unitType":unit,"unitIds":[gate.to_string()],"moveType":"fast","targetX":x,"targetZ":z})).unwrap();
    let delivery = &game.state.deliveries[0];
    assert_eq!(delivery.gate, gate);
    assert_eq!(delivery.card, 0);
    assert_eq!(delivery.movement, isle_rules::Travel::Fast);
    assert_eq!(delivery.pos, [x, z]);
    assert_eq!(game.state.credits[0], initial.credits[0] - card.cost());
    submit(&mut game, json!({"type":14,"cardIndex":0,"gate":gate})).unwrap();
    assert_eq!(
        game.state.deliveries[1].movement,
        isle_rules::Travel::Normal
    );
    assert_eq!(game.state.credits[0], 0);
    assert_eq!(game.state.deliveries[1].pos, initial.map().entries[0][gate]);
    assert_eq!(
        game.state.deliveries[1].tick,
        game.state.deliveries[0].tick + isle_rules::DELIVERY_DELAY_TICKS
    );
}
