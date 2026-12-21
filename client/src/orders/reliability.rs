use super::*;

// Hold back a real Buy until the next sync, as on a connected guest.
fn awaiting_purchase() -> (Game, u32) {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let commander = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == 0 && catalog().units[u.kind].commander)
        .unwrap();
    let choose = commander.mounted.unwrap_or(commander.id);
    let pos = g.map().entries[0][1];
    let card = (0..g.deck().cards.len())
        .find(|&i| {
            g.available(i) > 0
                && g.deck().cards[i].cost() <= g.state().credits[0]
                && g.state().deployable(0, i, pos)
        })
        .unwrap();
    g.perform(Action::Card(card));
    assert_eq!(g.buying, Some(card));
    g.selecting = Some(g.state().next_id);
    assert!(g.sim.as_mut().unwrap().apply(0, Order::Buy { card, pos }));
    g.clear_task();
    (g, choose)
}

#[test]
fn delayed_purchase_respects_newer_selection_clear_and_all() {
    for action in 0..3 {
        let (mut g, commander) = awaiting_purchase();
        match action {
            0 => g.perform(Action::Select(commander)),
            1 => g.perform(Action::Clear),
            _ => g.perform(Action::All),
        }
        let selected = g.selected.clone();
        if action == 0 {
            assert_eq!(selected, [commander]);
        }
        g.sync();
        assert_eq!(g.selected, selected, "manual action {action}");
        assert!(g.selecting.is_none());
    }
}

#[test]
fn an_untouched_purchase_still_selects_the_new_vehicle() {
    let (mut g, _) = awaiting_purchase();
    let first = g.selecting.unwrap();
    g.sync();
    assert_eq!(g.selected, [first]);
    assert!(g.selecting.is_none());
}

fn planned_wave() -> Game {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let sim = g.sim.as_mut().unwrap();
    sim.credits[0] = 1500;
    g.sync();
    let card = g.state().remaining[0].iter().position(|&n| n >= 2).unwrap();
    g.perform(Action::Plan);
    for gate in [0, 1] {
        g.perform(Action::Card(card));
        g.perform(Action::Gate(Some(gate)));
        g.perform(Action::Mode(Mode::Fast));
        g.target(g.map().zones[gate].pos, false, None);
    }
    assert_eq!(g.wave.items.len(), 2);
    g
}

#[test]
fn a_shortage_points_to_the_excess_wave_order_before_resubmission() {
    let mut g = planned_wave();
    let card = g.wave.items[0].card;
    g.sim.as_mut().unwrap().remaining[0][card] = 1;
    g.sync();
    let items = hud::layout(&g);
    assert_eq!(g.wave_shortage(), Some(1));
    assert!(!items.iter().any(|i| i.action == Some(Action::ConfirmWave)));
    g.order_feedback.advance(0.1);
    g.perform(Action::ConfirmWave);
    assert!(g.wave.editing && !g.wave.confirmed);
    assert!(g.order_feedback.new.is_none());
    g.perform(Action::Undo);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.action == Some(Action::ConfirmWave))
    );
}

#[test]
fn a_shortage_after_confirmation_reopens_the_draft_before_dispatch() {
    let mut g = planned_wave();
    let plan = g.wave.items.clone();
    g.sim.as_mut().unwrap().credits[0] = 0;
    g.sync();
    g.perform(Action::ConfirmWave);
    assert!(g.wave.confirmed);
    g.sim.as_mut().unwrap().remaining[0][plan[0].card] = 1;
    g.sync();
    g.flush_wave();
    assert!(g.wave.editing && !g.wave.confirmed);
    assert_eq!(g.wave.items, plan);
}

#[test]
fn rejected_wave_keeps_the_editable_plan_and_does_not_retry() {
    let mut g = planned_wave();
    let plan = g.wave.items.clone();
    let card = plan[0].card;
    g.sim.as_mut().unwrap().remaining[0][card] = 1;
    g.perform(Action::ConfirmWave);
    assert_eq!(g.order_feedback.new, Some(Response::Rejected));
    assert_eq!(g.wave.items, plan);
    assert!(g.wave.editing && !g.wave.confirmed);
    g.sim.as_mut().unwrap().remaining[0][card] = 2;
    g.flush_wave();
    assert!(g.state().deliveries.is_empty());
    g.perform(Action::DropOrder(1));
    g.perform(Action::ConfirmWave);
    assert!(g.wave.items.is_empty());
    assert_eq!(g.state().deliveries.len(), 1);
}

#[test]
fn shift_boarding_and_occupying_confirm_the_queued_action() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let (squad, transport) = g
        .state()
        .units
        .iter()
        .find_map(|u| u.mounted.map(|id| (u.id, id)))
        .unwrap();
    g.perform(Action::Select(transport));
    g.perform(Action::Command(Command::Unload));
    g.perform(Action::Select(squad));
    assert_eq!(g.selected, [squad]);
    let waypoint = g.map().zones[0].pos;
    for (command, expected) in [
        (Command::Mount(transport), "Queued boarding"),
        (Command::Garrison(0), "Queued garrison"),
    ] {
        g.issue(Command::Move(waypoint), false);
        g.order_feedback.advance(0.1);
        g.issue(command, true);
        assert_eq!(g.order_feedback.new, Some(Response::Queued), "{}", g.notice);
        assert!(
            g.notice.starts_with(expected) && g.notice.contains("2 orders"),
            "{}",
            g.notice
        );
        assert_eq!(g.unit(squad).unwrap().orders.last(), Some(&command));
    }
}

fn pending(ticket: u64, deployment: bool) -> PendingOrder {
    PendingOrder {
        ticket,
        label: if deployment {
            "Deployment"
        } else {
            "Reinforcements"
        },
        first_order: None,
        sent: Instant::now(),
        deployment,
        destination: None,
        queued: false,
        single: None,
        requested: 1,
        dismount: None,
    }
}

#[test]
fn partial_disembark_only_replaces_the_carriers_that_unloaded_our_troops() {
    // Carrier 3 carries two of our squads and 5 has allied troops.
    // Carrier 1 cannot unload and carrier 7 is destroyed.
    let mut g = Game {
        selected: vec![5, 3, 9, 1, 7],
        ..default()
    };
    let unit = |id, mounted, owner| Unit {
        id,
        owner,
        mounted,
        hp: 10.,
        ..default()
    };
    g.view.state.units = vec![
        unit(1, None, 0),
        unit(2, Some(1), 0),
        unit(3, None, 0),
        unit(4, Some(3), 0),
        unit(5, None, 0),
        unit(6, Some(5), 2),
        unit(7, None, 0),
        unit(8, Some(7), 0),
        unit(9, None, 0),
        unit(10, Some(3), 0),
    ];
    let order = Order::Disembark(g.selected.clone());
    let dismount = Dismount::capture(&g, &order).unwrap();
    for u in &mut g.view.state.units {
        if u.id == 7 {
            u.hp = 0.;
        }
        if u.id != 2 {
            u.mounted = None;
        }
    }
    dismount.confirm(&mut g.selected, &g.view.state.units);
    g.sync_selection();
    assert_eq!(g.selected, [5, 4, 10, 9, 1]);
}

#[test]
fn rejected_or_superseded_disembark_cannot_reselect_a_passenger() {
    for accepted in [false, true] {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        let carrier = g.state().units.iter().find_map(|u| u.mounted).unwrap();
        g.perform(Action::Select(carrier));
        let order = Order::Disembark(vec![carrier]);
        let dismount = Dismount::capture(&g, &order);
        g.pending_orders.push(PendingOrder {
            dismount,
            ..pending(1, false)
        });
        if accepted {
            // Explicitly selecting the same carrier is still a new choice.
            g.perform(Action::Select(carrier));
        }
        assert!(g.sim.as_mut().unwrap().apply(0, order));
        g.sync();
        assert_eq!(g.selected, [carrier]);
        g.view.receipts = serde_json::from_value(serde_json::json!({
            "newest": 1, "seen": 1, "accepted": u8::from(accepted)
        }))
        .unwrap();
        g.confirm_orders();
        assert_eq!(g.selected, [carrier]);
    }
}

#[test]
fn a_rejected_deployment_cannot_cancel_a_second_purchase() {
    let (mut g, _) = awaiting_purchase();
    let first = g.selecting.unwrap();
    g.pending_orders
        .extend([pending(1, true), pending(2, true)]);
    g.view.receipts = serde_json::from_str(r#"{"newest":1,"seen":1,"accepted":0}"#).unwrap();
    g.confirm_orders();
    g.sync_selection();
    assert_eq!(g.selecting, Some(first));
    g.view.receipts = serde_json::from_str(r#"{"newest":2,"seen":3,"accepted":1}"#).unwrap();
    g.confirm_orders();
    g.sync();
    assert_eq!(g.selected, [first]);
    assert!(!g.deploying());
}

#[test]
fn pending_deployment_still_gets_its_receipt_after_manual_selection() {
    let (mut g, commander) = awaiting_purchase();
    g.pending_orders.push(pending(1, true));
    g.perform(Action::Select(commander));
    assert!(g.deploying());
    g.view.receipts = serde_json::from_str(r#"{"newest":1,"seen":1,"accepted":1}"#).unwrap();
    g.confirm_orders();
    g.sync();
    assert_eq!(g.selected, [commander]);
    assert_eq!(g.order_feedback.new, Some(Response::Accepted));
    assert!(!g.deploying());
}

#[test]
fn network_wave_waits_for_its_own_receipt_before_discarding_the_plan() {
    for outcome in [Some(true), Some(false), None] {
        let mut g = planned_wave();
        let plan = g.wave.items.clone();
        g.wave.editing = false;
        g.wave.confirmed = true;
        g.wave.submitted = Some(2);
        let mut sent = pending(2, false);
        g.pending_orders.push(pending(1, false));
        g.view.receipts = serde_json::from_str(r#"{"newest":1,"seen":1,"accepted":1}"#).unwrap();
        if outcome.is_none() {
            sent.sent -= Duration::from_secs(4);
        }
        g.confirm_orders();
        g.pending_orders.push(sent);
        let controls = [
            Action::Plan,
            Action::ConfirmWave,
            Action::Undo,
            Action::ClearWave,
        ];
        assert!(
            !hud::layout(&g)
                .iter()
                .any(|item| item.action.is_some_and(|a| controls.contains(&a)))
        );
        for action in controls {
            g.perform(action);
        }
        for action in [Action::Card(plan[0].card), Action::Group(0)] {
            g.notice.clear();
            g.perform(action);
            assert_eq!(g.notice, "Waiting for wave confirmation");
        }
        g.flush_wave();
        assert_eq!(g.wave.items, plan);
        assert!(g.state().deliveries.is_empty());
        g.view.receipts = serde_json::from_str(match outcome {
            Some(true) => r#"{"newest":2,"seen":3,"accepted":3}"#,
            Some(false) => r#"{"newest":2,"seen":3,"accepted":2}"#,
            None => r#"{"newest":1,"seen":1,"accepted":1}"#,
        })
        .unwrap();
        g.confirm_orders();
        assert_eq!(g.wave.submitted, None);
        assert!(!g.wave.confirmed);
        if outcome == Some(true) {
            assert!(g.wave.items.is_empty() && !g.wave.editing);
        } else {
            assert_eq!(g.wave.items, plan);
            assert!(g.wave.editing);
            g.flush_wave();
            assert!(g.state().deliveries.is_empty());
            if outcome.is_none() {
                assert!(g.notice.contains("Check arrivals"));
            }
        }
    }
}

#[test]
#[ignore = "local UDP"]
fn lan_guest_retains_selection_queue_and_rejected_wave() {
    let host = Session::host(true);
    let deadline = Instant::now() + Duration::from_secs(20);
    let wait = || {
        assert!(Instant::now() < deadline, "LAN order deadline");
        std::thread::sleep(Duration::from_millis(5));
    };
    let code = loop {
        let v = host.view();
        assert!(v.error.is_none(), "{:?}", v.error);
        if let Some(invite) = v.invite {
            break invite;
        }
        wait();
    };
    let mut g = Game::default();
    g.launch(Room::Guest);
    g.session = Some(Session::join(code));
    let sync = |g: &mut Game| {
        wait();
        g.sync();
        assert!(g.view.error.is_none(), "{:?}", g.view.error);
    };
    while !g.can_order() {
        sync(&mut g);
    }
    let receive = |g: &mut Game| {
        while !g.pending_orders.is_empty() {
            sync(g);
        }
    };
    let team = g.team();
    let pos = g.map().entries[team][1];
    let card = g
        .deck()
        .cards
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            c.transport.is_some()
                && catalog().units[c.unit].category == "INF"
                && g.available(*i) >= 2
                && g.state().deployable(team, *i, pos)
        })
        .min_by_key(|(_, c)| c.cost())
        .unwrap()
        .0;
    g.perform(Action::Card(card));
    g.target(pos, false, None);
    receive(&mut g);
    assert_eq!(g.selected.len(), 1);
    let carrier = g.selected[0];
    let squad = g
        .state()
        .units
        .iter()
        .find(|u| u.mounted == Some(carrier))
        .unwrap()
        .id;
    g.perform(Action::Card(card));
    g.target(pos, false, None);
    assert!(g.deploying());
    g.perform(Action::Select(carrier));
    receive(&mut g);
    assert_eq!(g.selected, [carrier]);
    assert_eq!(
        g.state()
            .units
            .iter()
            .filter(|u| u.owner == team && u.present())
            .count(),
        2
    );
    host.order(Order::Starter);
    host.order(Order::Ready);
    g.perform(Action::Vote);
    while g.state().phase != Phase::Playing {
        sync(&mut g);
    }
    // Two Z presses before the next guest snapshot should cancel out.
    let original = g.unit(carrier).unwrap().return_fire;
    for _ in 0..2 {
        g.issue_selection(Order::ToggleFire(g.selected.clone()));
    }
    assert_eq!(g.pending_orders.len(), 2);
    let tickets: Vec<_> = g.pending_orders.iter().map(|p| p.ticket).collect();
    receive(&mut g);
    assert!(
        tickets
            .iter()
            .all(|&id| g.view.receipts.count(id) == Some(1))
    );
    assert_eq!(g.unit(carrier).unwrap().return_fire, original);
    g.perform(Action::Command(Command::Unload));
    assert_eq!(g.selected, [carrier]);
    receive(&mut g);
    assert_eq!(g.selected, [squad]);
    g.perform(Action::Command(Command::DigIn));
    receive(&mut g);
    assert_eq!(g.unit(squad).unwrap().orders, [Command::DigIn]);
    // Only the second carrier still has passengers. Change selection
    // before the receipt arrives and check the original denominator.
    let second = g
        .state()
        .units
        .iter()
        .find_map(|u| {
            (u.owner == team && u.mounted != Some(carrier))
                .then_some(u.mounted)
                .flatten()
        })
        .unwrap();
    g.selected = vec![carrier, second];
    g.perform(Action::Command(Command::Unload));
    g.perform(Action::Select(squad));
    receive(&mut g);
    assert!(g.notice.contains("1 of 2 units"), "{}", g.notice);
    assert_eq!(g.selected, [squad]);
    eprintln!("Partial receipt after selection changed: {}", g.notice);
    let point = g.map().zones[0].pos;
    g.issue(Command::Move(point), false);
    g.issue(Command::Mount(carrier), true);
    receive(&mut g);
    assert_eq!(
        g.unit(squad).unwrap().orders,
        [Command::Move(point), Command::Mount(carrier)]
    );
    assert_eq!(g.order_feedback.new, Some(Response::Queued));
    eprintln!("LAN guest kept the manual selection and the host returned Move then Mount.");

    // An older draft exceeds today's reserve by one card.
    let (card, count) = g
        .deck()
        .cards
        .iter()
        .enumerate()
        .filter(|(_, c)| catalog().units[c.unit].category != "AIR")
        .map(|(i, _)| (i, g.available(i) + 1))
        .filter(|(_, n)| *n >= 2 && *n <= 64)
        .min_by_key(|&(i, n)| g.deck().cards[i].cost() * n)
        .unwrap();
    let item = Reinforcement {
        card,
        pos,
        gate: Some(1),
        movement: Travel::Fast,
    };
    let plan = vec![item; count as usize];
    let cash = g.state().credits[team];
    g.wave.items = plan.clone();
    // Before the next snapshot, the client's last stock report is too high.
    g.view.state.remaining[team][card] = count;
    g.perform(Action::ConfirmWave);
    assert!(g.wave.submitted.is_some());
    receive(&mut g);
    assert_eq!(g.wave.items, plan);
    assert!(g.wave.editing && !g.wave.confirmed);
    assert_eq!(g.state().credits[team], cash);
    g.perform(Action::Undo);
    let cost = g.wave_cost();
    g.perform(Action::ConfirmWave);
    g.flush_wave();
    assert_eq!(g.pending_orders.len(), 1);
    receive(&mut g);
    assert!(g.wave.items.is_empty());
    assert_eq!(g.state().credits[team], cash - cost);
    eprintln!(
        "Host rejected an overstock wave. Retained all {count} lines and charged once after correction."
    );
}

#[test]
fn partial_moves_and_lines_report_how_many_units_received_the_order() {
    let mut g = Game {
        board: 3,
        ..Default::default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let from_category = |class: &str| {
        g.state()
            .units
            .iter()
            .find(|u| u.owner == 0 && u.present() && catalog().units[u.kind].category == class)
            .unwrap()
            .id
    };
    let (tank, heli) = (from_category("TNK"), from_category("HEL"));
    g.selected = vec![tank, heli];
    let water = [0., 7000.];
    assert!(g.map().nearby_ground(water).is_none());
    for queued in [false, true] {
        g.target(water, queued, None);
        assert!(g.unit(tank).unwrap().orders.is_empty());
        assert!(!g.unit(heli).unwrap().orders.is_empty());
        assert!(g.notice.contains("1 of 2 units"), "{}", g.notice);
        assert_eq!(
            g.order_feedback.new,
            Some(if queued {
                Response::Queued
            } else {
                Response::Accepted
            })
        );
    }
    // Only the airborne slot fits in an all-water line.
    assert!(g.order(Order::Formation {
        movement: Travel::Normal,
        slots: vec![(heli, water)]
    }));
    assert!(g.notice.contains("1 of 2 units"), "{}", g.notice);
}
