use super::*;

#[test]
fn every_playable_map_is_at_least_a_hundred_kilometres_wide() {
    assert_eq!(maps::COUNT, 5);
    for id in 0..maps::COUNT {
        let map = maps::get(id);
        assert!(
            map.size >= 100_000.,
            "{} is {} metres wide",
            map.name,
            map.size
        );
    }
}

#[test]
fn first_authored_board_uses_the_conquest_economy() {
    let state = State::default();
    assert_eq!(state.credits, [1500, 1500]);

    assert_eq!(INCOME_TICKS, 60 * HZ);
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
fn every_board_uses_the_same_51_minute_clock_and_scaled_target() {
    for map_id in 0..maps::COUNT {
        let state = State {
            map_id,
            ..Default::default()
        };
        let payout: u32 = state.map().zones.iter().map(|z| z.points).sum();
        assert_eq!(state.regulation(), 51 * 60 * HZ, "{}", state.map().name);
        assert_eq!(state.goal(), 255 * payout);
        assert_eq!((state.regulation() - 1) / INCOME_TICKS, 50);
    }
}
