use super::*;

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
