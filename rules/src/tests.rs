use super::*;

#[test]
fn team_ping_reaches_the_sender_and_their_ally_only() {
    let mut s = State::default();
    assert!(s.add_guest(0, s.decks[0].clone()));
    let pos = [123., -456.];
    assert!(s.apply(
        2,
        Order::Ping {
            kind: PingKind::Attack,
            pos
        }
    ));
    assert_eq!(s.for_seat(0).pings[0].owner, 2);
    assert_eq!(s.for_seat(2).pings[0].owner, 0);
    assert_eq!(s.for_seat(2).pings[0].pos, pos);
    assert!(s.for_seat(1).pings.is_empty());
}

#[test]
fn team_ping_cooldown_and_expiry_run_even_after_ready_at_tick_zero() {
    let mut s = State::default();
    assert!(s.add_guest(0, s.decks[0].clone()));
    assert!(s.apply(0, Order::Ready));
    let mark = |kind| Order::Ping { kind, pos: [0.; 2] };
    assert!(s.apply(0, mark(PingKind::EnemySpotted)));
    assert!(s.apply(2, mark(PingKind::ArtilleryHere)));
    for _ in 1..PING_COOLDOWN {
        s.step();
    }
    assert!(!s.apply(0, mark(PingKind::Attack)));
    s.step();
    assert!(s.apply(0, mark(PingKind::WatchOut)));
    assert_eq!(s.pings.len(), 2);
    for _ in PING_COOLDOWN..PING_TICKS {
        s.step();
    }
    assert_eq!(s.pings.len(), 1);
    assert_eq!(s.pings[0].kind, PingKind::WatchOut);
    assert_eq!(s.tick, 0);
    assert!(s.apply(1, Order::Ready));
    assert!(s.apply(2, Order::Ready));
    for _ in 0..PING_COOLDOWN {
        s.step();
    }
    assert!(s.pings.is_empty());
}

#[test]
fn team_pings_reject_bad_positions_and_end_with_the_match() {
    let mut s = State::default();
    let ping = |pos| Order::Ping {
        kind: PingKind::Attack,
        pos,
    };
    for pos in [[f32::NAN, 0.], [1., f32::INFINITY], [-s.map().size, 0.]] {
        assert!(!s.apply(0, ping(pos)));
    }
    assert!(!s.apply(usize::MAX, ping([0.; 2])));
    assert!(s.apply(0, Order::Ready));
    assert!(s.apply(1, Order::Ready));
    let corner = [s.map().size * 0.5; 2];
    assert!(s.apply(1, ping(corner)));
    s.tick = s.duration() - 1;
    s.step();
    assert!(s.pings.is_empty());
    assert!(!s.apply(1, ping(corner)));
}

#[test]
fn every_playable_map_is_twenty_kilometres_wide() {
    for id in 0..maps::COUNT {
        let map = maps::get(id);
        assert!(
            map.size == 20_000.,
            "{} is {} metres wide",
            map.name,
            map.size
        );
    }
}

#[test]
fn wave_uses_the_chosen_route_and_rejects_a_bad_gate_atomically() {
    let mut s = State::default();
    s.apply(0, Order::Ready);
    s.apply(1, Order::Ready);
    let pos = s.map().zones[0].pos;
    let planned = Reinforcement {
        card: 0,
        pos,
        gate: Some(2),
        movement: Travel::Fast,
    };
    let before = s.clone();
    assert!(!s.apply(
        0,
        Order::Reinforce(vec![
            planned,
            Reinforcement {
                gate: Some(3),
                ..planned
            }
        ])
    ));
    assert_eq!(s, before);
    assert!(s.apply(0, Order::Reinforce(vec![planned])));
    let gate = s.map().entries[0][2];
    assert_eq!(s.deliveries[0].gate, 2);
    for _ in 0..3 * HZ {
        s.step();
    }
    assert_eq!(s.units[0].pos, gate);
    assert!(matches!(s.units[0].orders.first(), Some(Action::Fast(_))));
}

#[test]
fn every_board_has_a_40_minute_limit_and_a_2000_point_goal() {
    for map_id in 0..maps::COUNT {
        let state = State {
            map_id,
            ..Default::default()
        };
        assert_eq!(state.duration(), 40 * 60 * HZ, "{}", state.map().name);
        assert_eq!(state.goal(), 2_000);
        assert_eq!((state.regulation() - 1) / INCOME_TICKS, 39);
    }
}

#[test]
fn default_match_uses_the_first_starter_of_each_faction() {
    let all = catalog::catalog();
    let first = &all.starters[0];
    let faction = |deck: &Deck| &all.divisions[deck.division].faction;
    let other = all
        .starters
        .iter()
        .position(|d| faction(d) != faction(first))
        .unwrap();
    assert_eq!(first.opponent(), other);
    assert_eq!(
        State::default().decks,
        [first.clone(), all.starters[other].clone()]
    );
}
