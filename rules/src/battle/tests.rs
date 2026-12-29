use super::*;

#[test]
fn opening_uses_deck_groups_and_paired_stock_before_the_clock_runs() {
    let mut game = State::default();
    assert!(game.apply(0, Order::Starter));
    assert!(game.credits[0] >= 100 && game.credits[0] < START_CREDITS);
    assert!(game.units.iter().any(|u| u.mounted.is_some()));
    for (i, card) in game.decks[0].cards.iter().enumerate() {
        let bought = game
            .units
            .iter()
            .filter(|u| u.card == i && u.mounted.is_none())
            .count();
        assert_eq!(
            card.quantity - game.remaining[0][i],
            (bought + game.hangar.iter().filter(|a| a.card == i).count()) as u32
        );
    }
    assert_eq!(game.tick, 0);
    assert!(game.for_seat(1).units.is_empty());
    assert!(game.apply(0, Order::Ready));
    let frozen = game.clone();
    assert!(!game.apply(0, Order::Starter));
    assert!(!game.apply(0, Order::ResetPlan));
    game.step();
    assert_eq!(game, frozen);
}

fn playing() -> State {
    let mut s = State::default();
    for team in [0, 1] {
        assert!(s.apply(team, Order::Ready));
    }
    s
}

fn advance(state: &mut State, ticks: u32) {
    for _ in 0..ticks {
        state.step();
    }
}

fn half_turn_ticks(u: &Unit) -> u32 {
    (PI / (u.data().turn_rate(u.veterancy) * STEP)).ceil() as u32
}

#[test]
fn capture_is_rectangular_timed_and_contested_before_payout() {
    let mut s = playing();
    let zone = &maps::get(s.map_id).zones[0];
    let at = |f: f32| [zone.pos[0] + f * zone.size[0], zone.pos[1]];
    let unit = Unit {
        id: 1,
        kind: kind("sdf_bastion_commander"),
        hp: 100.,
        morale: 100.,
        return_fire: true,
        pos: at(-0.5),
        ..Default::default()
    };
    s.units.push(unit.clone());
    advance(&mut s, 3 * HZ - 1);
    assert_eq!(s.zones[0].owner, None);
    s.step();
    assert_eq!(s.zones[0].owner, Some(0));
    s.units.push(Unit {
        team: 1,
        id: 2,
        kind: kind("sdf_trooper"),
        pos: at(0.5),
        ..unit
    });
    s.step();
    assert!(!s.zones[0].contested);
    s.units[1].kind = kind("vanguard_command_skimmer");
    advance(&mut s, HZ - 1);
    assert!(s.zones[0].contested);
    assert_eq!(s.scores, [0, 0]);
    s.units.remove(1);
    s.units[0].kind = kind("sdf_trooper");
    advance(&mut s, SCORE_TICKS);
    assert_eq!(s.scores, [zone.points, 0]);
    s.units.push(Unit {
        id: 3,
        team: 1,
        kind: kind("vanguard_command_skimmer"),
        pos: at(0.5),
        hp: 10.,
        morale: 100.,
        return_fire: true,
        ..Default::default()
    });
    advance(&mut s, 3 * HZ - 1);
    assert_eq!(s.zones[0].owner, Some(0));
    s.step();
    assert_eq!(s.zones[0].owner, Some(1));
}

#[test]
fn income_and_play_stop_at_the_limit_even_with_a_contested_flag() {
    let mut s = playing();
    assert_eq!(s.credits, [START_CREDITS; 2]);
    advance(&mut s, INCOME_TICKS - 1);
    assert_eq!(s.credits, [START_CREDITS; 2]);
    s.step();
    assert_eq!(s.credits, [START_CREDITS + INCOME; 2]);
    s.tick = s.regulation() - 1;
    let pos = s.map().zones[0].pos;
    for team in 0..2 {
        s.units.push(Unit {
            id: team as u32 + 1,
            team,
            kind: kind("sdf_bastion_commander"),
            pos,
            hp: 20.,
            return_fire: true,
            ..Default::default()
        });
    }
    s.step();
    assert!(s.zones[0].contested);
    assert_eq!(s.credits, [START_CREDITS + INCOME; 2]);
    assert_eq!(s.phase, Phase::Finished);
    assert_eq!(s.winner, None);
    s.step();
    assert_eq!(s.tick, s.duration());
}

#[test]
fn per_gate_dispatch_is_atomic_and_uses_the_delivery_delay() {
    let mut s = playing();
    let pos = s.map().zones[0].pos;
    let before = s.clone();
    assert!(!s.apply(0, Order::Wave(vec![(0, pos), (usize::MAX, pos)])));
    assert_eq!(s, before);
    assert!(s.apply(0, Order::Wave(vec![(0, pos), (1, pos)])));
    assert!(s.deliveries.iter().all(|d| d.movement == Travel::Fast));
    assert_eq!(s.deliveries[1].tick, 2 * DELIVERY_DELAY_TICKS);
    advance(&mut s, DELIVERY_DELAY_TICKS - 1);
    assert!(s.units.is_empty());
    s.step();
    assert_eq!(s.units.len(), 2);
    assert_eq!(s.units[1].mounted, Some(s.units[0].id));
    assert_eq!(s.units[0].orders, [Action::Fast(pos)]);
    assert!(!s.units[0].path.is_empty());
    advance(&mut s, DELIVERY_DELAY_TICKS);
    assert_eq!(s.units.len(), 4);
    assert_eq!(s.units[0].pos, s.units[1].pos);
}

fn order(s: &mut State, id: u32, action: Action) -> bool {
    s.apply(
        0,
        Order::Command {
            ids: vec![id],
            action,
            queue: false,
        },
    )
}

fn squad() -> State {
    let mut s = State::default();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card: 0, pos }));
    assert!(s.apply(0, Order::Ready));
    assert!(s.apply(1, Order::Ready));
    s
}

fn board_within(s: &mut State, passenger: usize, seconds: u32) {
    for _ in 0..seconds * HZ {
        if s.units[passenger].mounted.is_some() {
            break;
        }
        s.step();
    }
    assert_eq!(s.units[passenger].mounted, Some(1));
}

#[test]
fn the_carrier_brakes_before_boarding_a_moving_squad() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-1600., 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    for _ in 0..23 * HZ {
        let speed = s.units[0].drive_speed;
        s.step();
        let truck = &s.units[0];
        assert!(
            speed - truck.drive_speed <= truck.data().braking_mps2 * STEP + 0.001,
            "boarding from {speed} m/s"
        );
        if s.units[1].mounted.is_some() {
            break;
        }
    }
    assert_eq!(s.units[1].mounted, Some(1));
    assert_eq!(s.units[0].drive_speed, 0.);
}

#[test]
fn boarding_closes_the_gap_from_both_sides_and_stops_at_contact() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-1600., 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    advance(&mut s, HZ);
    assert!(s.units[1].pos[0] < -1600.);
    assert!(
        s.units[0].pos[0] > -2200.,
        "the truck must come to meet the squad"
    );
    // Meeting in the middle saves time even including acceleration and braking.
    let data = s.units[0].data();
    let cruise = data.road_mps();
    let solo =
        600. / cruise + cruise * 0.5 * (data.acceleration_mps2.recip() + data.braking_mps2.recip());
    let after_one_second = s.tick;
    board_within(&mut s, 1, 22);
    let time = 1. + (s.tick - after_one_second) as f32 * STEP;
    assert!(time < solo);
    let pickup = s.units[0].pos;
    assert!((pickup[0] + 1600. + s.units[1].data().road_mps() * time).abs() < 3.1);
    assert_eq!(s.units[0].drive_speed, 0.);
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, pickup);
    assert_eq!(s.units[1].pos, pickup);
    assert!(s.units[0].path.is_empty() && s.units[0].orders.is_empty());
}

#[test]
fn wheeled_pickup_waits_for_a_squad_inside_its_turning_circle() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    let start = [-4900., 0.];
    s.units[0].pos = start;
    s.units[1].pos = [start[0], s.units[0].data().min_turn_radius_m()];
    assert!(order(&mut s, 2, Action::Mount(1)));
    for _ in 0..2 * HZ {
        s.step();
        assert_eq!(s.units[0].pos, start);
        assert_eq!(s.units[0].heading, 0.);
    }
    assert_eq!(s.units[1].mounted, Some(1));
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn a_truck_backs_up_to_hitch_a_gun_just_behind_it() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    let start = [-2200., 0.];
    assert!(s.map().paved(start));
    s.units[0].pos = start;
    s.units[1].pos = [start[0] - movement::DRAWBAR, 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    s.step();
    let truck = &s.units[0];
    let step = truck.data().acceleration_mps2 * STEP * STEP * 0.5;
    assert!((truck.pos[0] - start[0] + step).abs() < 0.001);
    assert_eq!(truck.heading, 0.);
    let hitch = s.units[1].hitch_ticks();
    advance(&mut s, 3 * HZ + hitch);
    assert!(s.units[1].hitched());
}

#[test]
fn boarding_does_not_steer_an_allied_commanders_transport() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].owner = 2;
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2170., 0.];
    assert!(!order(&mut s, 1, Action::Pickup(2)));
    assert!(order(&mut s, 2, Action::Mount(1)));
    advance(&mut s, 8 * HZ);
    assert_eq!(s.units[0].pos, [-2200., 0.]);
    assert_eq!(s.units[1].mounted, Some(1));
}

#[test]
fn boarding_resumes_interrupted_travel_but_honours_later_orders() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-1900., 0.];
    s.units[1].pos = [-1600., 0.];
    let onward = Action::Fast([-2200., 0.]);
    assert!(!order(&mut s, 1, Action::Pickup(2)));
    assert!(order(&mut s, 1, onward));
    assert!(order(&mut s, 2, Action::Mount(1)));
    assert_eq!(s.units[0].orders, [Action::Pickup(2), onward]);
    advance(&mut s, HZ);
    let pickup_leg = s.units[0].pos;
    assert!(pickup_leg[0] > -1900.);

    let mut stopped = s.clone();
    assert!(order(&mut stopped, 1, Action::Stop));
    advance(&mut stopped, 2 * HZ);
    let truck = &s.units[0];
    let runout = truck.drive_speed.powi(2) / (2. * truck.data().braking_mps2);
    assert!((distance(stopped.units[0].pos, pickup_leg) - runout).abs() < 0.01);
    assert_eq!(stopped.units[0].drive_speed, 0.);
    assert!(stopped.units[0].orders.is_empty());

    let mut cancelled = s.clone();
    assert!(order(&mut cancelled, 2, Action::Stop));
    // Resuming the westbound trip first requires a U-turn.
    let turn = half_turn_ticks(&s.units[0]);
    advance(&mut cancelled, turn + 5 * HZ);
    assert_eq!(cancelled.units[0].orders, [onward]);
    assert!(cancelled.units[0].pos[0] < pickup_leg[0]);

    board_within(&mut s, 1, 15);
    assert_eq!(s.units[0].orders, [onward]);
    advance(&mut s, turn + 30 * HZ);
    assert_eq!(s.units[1].pos, [-2200., 0.]);
}

#[test]
fn boarding_routes_around_obstacles_with_either_unit_moving_first() {
    for (carrier, squad) in [(0, 1), (1, 0)] {
        let mut s = tactical_fixture(&["sdf_armored_transport", "sdf_trooper"]);
        s.units[0].pos = [-864.44, -800.];
        s.units[1].pos = [-735.56, -800.];
        assert!(!s.map().segment_open(s.units[0].pos, s.units[1].pos));
        s.units.swap(carrier, 0);
        s.units[0].id = 1;
        s.units[1].id = 2;
        let target = s.units[carrier].id;
        let passenger = s.units[squad].id;
        assert!(order(&mut s, passenger, Action::Mount(target)));
        for _ in 0..30 * HZ {
            let old = [s.units[0].pos, s.units[1].pos];
            s.step();
            for (from, u) in old.into_iter().zip(&s.units) {
                assert!(s.map().segment_open(from, u.pos));
            }
            if s.units[squad].mounted.is_some() {
                break;
            }
        }
        assert_eq!(s.units[squad].mounted, Some(target));
        assert!(s.units[carrier].orders.is_empty());
    }
}

#[test]
fn boarding_recovers_when_traffic_deflects_the_squad_off_the_shared_route() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-1600., 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    advance(&mut s, 14 * HZ);
    s.units[1].pos[1] += 6.;
    board_within(&mut s, 1, 10);
}

#[test]
fn boarding_a_helicopter_meets_on_ground_and_aborts_when_the_squad_is_lost() {
    let mut s = tactical_fixture(&["sdf_grav_lander", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-1600., 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    advance(&mut s, HZ);
    assert!(s.units[0].pos[0] > -2200. && s.units[1].pos[0] < -1600.);
    let mut lost = s.clone();
    lost.units[1].hp = 0.;
    advance(&mut lost, HZ);
    assert_eq!(lost.units[0].pos, s.units[0].pos);
    assert!(lost.units[0].orders.is_empty() && lost.units[0].path.is_empty());
    board_within(&mut s, 1, 21);
    assert!(s.map().walkable(s.units[0].pos));
}

#[test]
fn boarding_a_group_serves_the_nearest_squad_first_without_extra_movement() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper", "sdf_trooper"]);
    s.units[0].pos = [-1900., 0.];
    s.units[1].pos = [-2200., 0.];
    s.units[2].pos = [-1800., 0.];
    assert_eq!(s.command_count(0, &[2, 3], Action::Mount(1), false), 2);
    assert_eq!(s.units[0].orders, [Action::Pickup(3)]);
    advance(&mut s, HZ);
    assert!((s.units[0].pos[0] + 1900. - s.units[0].data().acceleration_mps2 * 0.5).abs() < 0.01);
    board_within(&mut s, 2, 8);
    assert_eq!(s.units[0].orders, [Action::Pickup(2)]);
    let turn = half_turn_ticks(&s.units[0]);
    advance(&mut s, turn + 21 * HZ);
    assert_eq!(s.units[1].mounted, Some(1));
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn boarding_helps_the_first_ready_squad_when_two_pickups_are_queued() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper", "sdf_trooper"]);
    s.units[0].pos = [-1900., 0.];
    s.units[1].pos = [-2000., 0.];
    s.units[2].pos = [-1750., 0.];
    assert!(order(&mut s, 2, Action::Move([-2100., 0.])));
    assert!(order(&mut s, 3, Action::Move([-1755., 0.])));
    assert!(s.command(0, &[2, 3], Action::Mount(1), true));
    board_within(&mut s, 2, 13);
    assert_eq!(s.units[1].orders.first(), Some(&Action::Move([-2100., 0.])));
}

#[test]
fn boarding_now_takes_priority_over_waiting_for_a_queued_squad() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper", "sdf_trooper"]);
    s.units[0].pos = [-1900., 0.];
    s.units[1].pos = [-2200., 0.];
    s.units[2].pos = [-1800., 0.];
    assert!(order(&mut s, 2, Action::Move([-2150., 0.])));
    assert!(s.command(0, &[2], Action::Mount(1), true));
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, [-1900., 0.]);
    assert!(order(&mut s, 3, Action::Mount(1)));
    board_within(&mut s, 2, 8);
    let turn = half_turn_ticks(&s.units[0]);
    advance(&mut s, turn + 20 * HZ);
    assert_eq!(s.units[1].mounted, Some(1));
}

#[test]
fn shift_boarding_and_garrison_preserve_the_current_move() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    let first = Action::Move(s.map().zones[0].pos);
    assert!(order(&mut s, infantry, first));
    for next in [
        Action::Move(s.map().zones[1].pos),
        Action::Mount(carrier),
        Action::Garrison(0),
    ] {
        let mut test = s.clone();
        assert!(test.command(0, &[infantry], next, true));
        assert_eq!(test.units[1].orders, [first, next]);
        assert_eq!(test.units[1].path, s.units[1].path);
        assert!(order(&mut test, infantry, next));
        assert_eq!(test.units[1].orders, [next]);
    }
}

#[test]
fn shift_boarding_in_a_mixed_group_tracks_the_moving_carrier() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    let [x, z] = s.units[0].pos;
    let waypoint = [x + 24., z];
    let pickup = [x + 60., z];
    assert!(order(&mut s, carrier, Action::Move(pickup)));
    assert!(order(&mut s, infantry, Action::Move(waypoint)));
    assert!(s.command(0, &[carrier, infantry], Action::Mount(carrier), true));
    assert_eq!(s.units[0].orders, [Action::Move(pickup)]);
    assert_eq!(
        s.units[1].orders,
        [Action::Move(waypoint), Action::Mount(carrier)]
    );
    advance(&mut s, 25 * HZ);
    assert_eq!(s.units[1].mounted, Some(carrier));
    assert_eq!(s.units[1].pos, pickup);
    assert!(s.units[1].path.is_empty() && s.units[1].orders.is_empty());
}

#[test]
fn shift_boarding_waits_briefly_for_an_unreachable_carrier() {
    let mut s = tactical_fixture(&["sdf_grav_lander", "sdf_trooper"]);
    let [x, z] = s.units[1].pos;
    let waypoint = [x + 8., z];
    assert!(order(&mut s, 2, Action::Move(waypoint)));
    assert!(s.command(0, &[2], Action::Mount(1), true));
    let water = [-0.10, -0.15].map(|v| v * s.map().size);
    assert!(!s.map().walkable(water));
    s.units[0].pos = water;
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].orders, [Action::Mount(1)]);
    let mut returning = s.clone();
    advance(&mut s, 3 * HZ);
    assert!(s.units[1].orders.is_empty());
    assert_eq!(s.units[1].pos, waypoint);
    assert_eq!(s.units[1].mounted, None);
    let pickup = [x + 80., z];
    assert!(order(&mut returning, 1, Action::Move(pickup)));
    advance(&mut returning, 4 * HZ);
    assert_eq!(returning.units[1].orders, [Action::Mount(1)]);
    // Skip the long flight. The final approach on foot still exceeds the retry window.
    returning.units[0].pos = pickup;
    advance(&mut returning, 30 * HZ);
    assert_eq!(returning.units[1].mounted, Some(1));
}

#[test]
fn shift_boarding_rechecks_capacity_when_the_squad_arrives() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    let [x, z] = s.units[0].pos;
    let waypoint = [x + 20., z];
    assert!(order(&mut s, infantry, Action::Move(waypoint)));
    assert!(s.command(0, &[infantry], Action::Mount(carrier), true));
    for _ in 0..s.units[0].data().capacity {
        let mut passenger = s.units[1].clone();
        passenger.stop();
        passenger.mounted = Some(carrier);
        passenger.id = s.next_id;
        s.next_id += 1;
        s.units.push(passenger);
    }
    advance(&mut s, 12 * HZ);
    assert_eq!(s.units[1].mounted, None);
    assert_eq!(s.units[1].pos, waypoint);
    assert!(s.units[1].path.is_empty() && s.units[1].orders.is_empty());
}

#[test]
fn shift_boarding_checks_the_door_again_after_motion() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    let center = s.map().buildings[0].pos;
    let door = s.map().nearby_ground(center).unwrap();
    let start = [0, 1].map(|i| door[i] + (door[i] - center[i]) * 10. / distance(center, door));
    assert!(s.map().segment_open(start, door));
    s.units[1].pos = start;
    assert!(order(&mut s, infantry, Action::Move(door)));
    assert!(s.command(0, &[carrier, infantry], Action::Garrison(0), true));
    assert!(s.units[0].orders.is_empty());
    s.step();
    assert_ne!(s.units[1].pos, start);
    assert_ne!(s.units[1].pos, door);
    let mut destroyed = s.clone();
    destroyed.buildings[0] = 0.;
    advance(&mut destroyed, 7 * HZ);
    assert_eq!(destroyed.units[1].building, None);
    assert_eq!(destroyed.units[1].pos, door);
    assert!(destroyed.units[1].orders.is_empty());
    advance(&mut s, 7 * HZ);
    assert_eq!(s.units[1].building, Some(0));
    assert!(s.units[1].orders.is_empty());
}

#[test]
fn shift_boarding_refuses_overflow_and_impossible_followups() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    let first = Action::Move(s.map().zones[0].pos);
    for _ in 0..31 {
        assert!(s.command(0, &[infantry], first, true));
    }
    for action in [Action::Mount(carrier), Action::Garrison(0)] {
        let mut full = s.clone();
        assert!(full.command(0, &[infantry], first, true));
        assert!(!full.command(0, &[infantry], action, true));
        assert_eq!(full.units[1].orders, [first; 32]);
        assert!(order(&mut full, infantry, action));
        assert!(!full.command(0, &[infantry], first, true));
        assert!(!full.command(0, &[infantry], action, true));
        assert_eq!(full.units[1].orders, [action]);
        // Stationed troops can still attack. Passengers cannot.
        assert_eq!(
            full.command(0, &[infantry], Action::AttackBuilding(1), true),
            matches!(action, Action::Garrison(_))
        );
    }
}

#[test]
fn passenger_can_reboard_and_motion_tracks_carrier() {
    let mut s = squad();
    let [carrier, passenger] = [s.units[0].id, s.units[1].id];
    assert!(!order(&mut s, passenger, Action::Move([0., 0.])));
    assert!(order(&mut s, carrier, Action::Unload));
    assert_eq!(s.units[1].mounted, None);
    assert!(order(&mut s, passenger, Action::Mount(carrier)));
    advance(&mut s, HZ);
    assert_eq!(s.units[1].mounted, Some(carrier));
    let destination = s.map().zones[0].pos;
    assert!(order(&mut s, carrier, Action::Fast(destination)));
    assert!(s.apply(
        0,
        Order::Command {
            ids: vec![carrier],
            action: Action::Reverse(s.map().entries[0][1]),
            queue: true
        }
    ));
    assert_eq!(s.units[0].orders.len(), 2);
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, s.units[1].pos);
    assert!(order(&mut s, carrier, Action::Stop));
    assert!(s.units[0].path.is_empty() && s.units[0].orders.is_empty());
}

#[test]
fn normal_foot_squad_can_occupy_leave_and_dig_in() {
    let mut s = squad();
    let [carrier, passenger] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    s.units[1].pos = s.map().buildings[0].pos;
    assert!(!order(&mut s, carrier, Action::Garrison(0)));
    assert!(order(&mut s, passenger, Action::Garrison(0)));
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].building, Some(0));
    assert!(order(&mut s, passenger, Action::Ungarrison));
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].building, None);
    assert!(order(&mut s, passenger, Action::DigIn));
    let id = s.map().site_count();
    advance(&mut s, 30 * HZ - 1);
    assert_eq!(s.buildings.len(), id);
    s.step();
    assert_eq!(s.buildings.len(), id + 1);
    assert_eq!(s.units[1].building, Some(id));
    assert!(s.units[1].dug_in);
}

#[test]
fn repeating_dig_in_keeps_progress_and_the_queued_attack() {
    let mut s = squad();
    let [carrier, infantry] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    assert!(order(&mut s, infantry, Action::DigIn));
    let attack = Action::AttackBuilding(0);
    assert!(s.command(0, &[infantry], attack, true));
    advance(&mut s, DIG_IN_TICKS - 1);
    assert!(order(&mut s, infantry, Action::DigIn));
    assert_eq!(s.units[1].elapsed, DIG_IN_TICKS - 1);
    assert_eq!(s.units[1].orders, [Action::DigIn, attack]);
    s.step();
    assert!(s.units[1].dug_in);
    assert_eq!(s.defenses.len(), 1);
    assert_eq!(s.units[1].orders, [attack]);
}

#[test]
fn mixed_team_command_and_nonfinite_target_cannot_change_state() {
    let mut s = squad();
    let id = s.units[0].id;
    let before = s.clone();
    assert!(!s.apply(
        1,
        Order::Command {
            ids: vec![id],
            action: Action::Stop,
            queue: false
        }
    ));
    assert!(!order(&mut s, id, Action::Move([f32::NAN, 0.])));
    assert!(!order(&mut s, id, Action::Attack(id)));
    assert_eq!(s, before);
}

#[test]
fn resupply_waits_four_seconds_before_repairs() {
    let mut s = squad();
    let hp = s.units[0].hp;
    s.units[0].hp = hp * 0.5;
    advance(&mut s, 4 * HZ - 1);
    assert_eq!(s.units[0].hp, hp * 0.5);
    s.step();
    assert!((s.units[0].hp - hp * 0.6).abs() < 0.001);
}

fn skirmish() -> State {
    let mut s = State::default();
    for seat in [0, 1] {
        let point = s.map().entries[seat][1];
        assert!(s.apply(
            seat,
            Order::Buy {
                card: if seat == 0 { 8 } else { 0 },
                pos: point
            }
        ));
        assert!(s.apply(seat, Order::Ready));
    }
    s
}

#[test]
fn spotted_target_orders_expire_outside_vision_and_never_reveal_cargo() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    assert!(!order(&mut s, id, Action::Attack(enemy)));
    assert_eq!(s.for_seat(0).units.len(), 1);
    let original = s.units[1].pos;
    s.units[1].pos = s.units[0].pos;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    assert_eq!(s.for_seat(0).units.len(), 2);
    s.units[1].pos = original;
    s.step();
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn combat_respects_aim_ammo_and_protection() {
    let mut s = skirmish();
    s.units[1].kind = kind("vanguard_command_squad");
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    s.units[1].pos = s.units[0].pos;
    s.units[1].return_fire = true;
    let hp = s.units[1].hp;
    s.units[1].born = 1;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    advance(&mut s, HZ / 2 - 1);
    assert_eq!(s.units[0].shot, None);
    advance(&mut s, HZ / 2);
    assert!(s.units[0].shot.is_some());
    assert!(s.units[0].ammo[1] < s.units[0].data().weapons[1].ammo);
    assert_eq!(s.units[1].hp, hp);
}

#[test]
fn destruction_ejects_the_occupant_and_deactivates_the_building() {
    let mut s = skirmish();
    let pos = s.map().buildings[0].pos;
    let id = s.units[0].id;
    for u in &mut s.units {
        u.pos = pos;
    }
    s.units[1].return_fire = true;
    s.units[1].building = Some(0);
    s.buildings[0] = 1.;
    assert!(order(&mut s, id, Action::AttackBuilding(0)));
    advance(&mut s, 8 * HZ);
    assert_eq!(s.buildings[0], 0.);
    assert_eq!(s.units[1].building, None);
    assert!(!order(&mut s, id, Action::AttackBuilding(0)));
}

#[test]
fn computer_uses_real_cards_holds_flags_and_spends_income() {
    let mut s = State::default();
    s.bot(1);
    assert!(s.ready[1]);
    assert!(!s.units.is_empty());
    assert!(s.apply(0, Order::Ready));
    let opening = s.credits[1];
    for _ in 0..72 * HZ {
        s.bot(1);
        s.step();
    }
    assert!(s.credits[1] < opening + INCOME);
    assert!(s.scores[1] > 0);
    assert_eq!(s.scores[0], 0);
}

#[test]
fn finished_round_swaps_decks_and_clears_all_dynamic_data() {
    let mut s = skirmish();
    let decks = s.decks.clone();
    assert!(s.apply(0, Order::Forfeit));
    assert_eq!(s.winner, Some(1));
    assert!(s.apply(1, Order::Rematch));
    assert!(s.apply(0, Order::Rematch));
    assert!(s.units.is_empty());
    assert_eq!(s.credits, [START_CREDITS; 2]);
    assert_eq!(s.phase, Phase::Lobby);
    assert_eq!(s.team(0), 1);
    assert_eq!(s.decks[s.team(0)], decks[0]);
}

#[test]
fn unarmed_empty_transport_can_be_recalled_or_sold() {
    let mut s = State::default();
    assert!(s.apply(0, Order::Deck(catalog().starters[2].clone())));
    let (card, kind) = s.decks[0]
        .cards
        .iter()
        .enumerate()
        .find_map(|(i, c)| {
            c.transport
                .filter(|&id| catalog().units[id].weapons.is_empty())
                .map(|id| (i, id))
        })
        .unwrap();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card, pos }));
    s.apply(0, Order::Ready);
    s.apply(1, Order::Ready);
    let id = s.units[0].id;
    assert!(!order(&mut s, id, Action::Sell));
    assert!(order(&mut s, id, Action::Unload));
    assert!(order(&mut s, id, Action::Sell));
    assert!(order(&mut s, id, Action::Stop));
    let credits = s.credits[0];
    s.step();
    assert_eq!(s.credits[0], credits);
    assert!(order(&mut s, id, Action::Sell));
    s.step();
    assert_eq!(s.credits[0], credits + catalog().units[kind].cost);
    assert_eq!(s.units.len(), 1);
    assert!(s.wrecks.is_empty());
}

#[test]
fn wrecks_are_remembered_only_after_discovery_and_reset_on_rematch() {
    let mut s = tactical_fixture(&["sdf_bastion_mbt", "sdf_trooper"]);
    s.enable_combat_feedback();
    let tank = &mut s.units[0];
    tank.team = 1;
    tank.owner = 1;
    tank.pos = [2100., 0.];
    tank.heading = 0.5;
    tank.weapons.push(WeaponState {
        bearing: Some(-0.75),
        ..Default::default()
    });
    tank.hp = 0.;
    assert!(s.finish_damage(0, 2, 0));
    advance(&mut s, HZ);
    assert_eq!(s.units.len(), 1);
    assert!(s.for_seat(0).wrecks.is_empty());
    let known = s.for_seat(1).wrecks;
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].pos, [2100., 0.]);
    assert_eq!(known[0].heading, 0.5);
    assert_eq!(known[0].turret, -1.25);
    assert_eq!(known[0].seen, [false; 2]);
    let start = s.units[0].pos;
    s.units[0].pos = [2093., 0.];
    advance(&mut s, HZ);
    assert_eq!(s.for_seat(0).wrecks, known);
    assert!(s.for_seat(0).wreck_cover(s.units[0].pos));
    s.units[0].pos = start;
    advance(&mut s, HZ);
    assert_eq!(s.for_seat(0).wrecks, known);
    assert!(s.apply(1, Order::Forfeit));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Rematch));
    }
    assert!(s.wrecks.is_empty());
}

fn autoplay(map: usize, a: usize, b: usize) -> State {
    let mut s = State::default();
    assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
    for (seat, n) in [a, b].into_iter().enumerate() {
        assert!(s.apply(seat, Order::Deck(catalog().starters[n].clone())));
        s.bot(seat);
    }
    let mut max_units = 0;
    while s.phase == Phase::Playing {
        s.bot(0);
        s.bot(1);
        s.step();
        max_units = max_units.max(s.units.len());
        if s.tick.is_multiple_of(10 * HZ) {
            for u in &s.units {
                assert!(u.alive());
                if u.train() {
                    // A rail bridge may cross water outside the road network.
                    let line = freight_line(map, u.team).unwrap();
                    let train = s.train_for(u.owner).unwrap();
                    assert_eq!(train.engine, Some(u.id));
                    assert_eq!(line.pose(train.metres).0, u.pos);
                    continue;
                }
                assert!(
                    u.mounted.is_some()
                        || u.airborne()
                        || u.close.flight_ticks > 0
                        || s.map().walkable(u.pos)
                        || u.building
                            .and_then(|id| s.building(id))
                            .is_some_and(|site| site.hp > 0.
                                && site.pos == u.pos
                                && u.path.is_empty()),
                    "{} {:?} outside navmesh on {} at {}",
                    u.kind,
                    u.pos,
                    map,
                    s.tick
                );
                assert!(u.mounted.is_none_or(|id| s.index(id).is_some()));
            }
        }
        assert!(s.tick <= s.duration());
    }
    eprintln!(
        "map {map}, decks {a} v {b}, t={}s, score {:?}, kills {:?}, peak units {max_units}",
        s.tick / HZ,
        s.scores,
        s.kills
    );
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.scores.iter().all(|s| *s > 0));
    s
}

#[test]
fn every_starter_has_a_legal_opening_on_all_five_maps() {
    for map in 0..maps::COUNT {
        for deck in &catalog().starters {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            assert!(s.apply(0, Order::Deck(deck.clone())));
            assert!(s.apply(0, Order::Starter));
            assert!(
                s.units.iter().any(|u| u.data().commander),
                "{} {map}",
                deck.id
            );
            assert!(s.credits[0] >= 100);
            assert!(s.units.iter().all(|u| s.deployable(0, u.card, u.pos)));
            assert!(
                deck.opening_cards()
                    .iter()
                    .all(|&i| s.remaining[0][i] < deck.cards[i].quantity)
            );
        }
    }
}

#[test]
#[ignore = "runs full-length authored battles, use --release"]
fn commanders_finish_each_map_beyond_black_isle() {
    // The replay test runs the same full-match checks twice on Black Isle (map 0).
    for map in 1..maps::COUNT {
        autoplay(map, map % 4, 4 + map % 4);
    }
}

#[test]
#[ignore = "simulates each seat twice through the same deterministic round"]
fn skirmishes_replay_identically() {
    let s = autoplay(0, 0, 4);
    assert_eq!(s, autoplay(0, 0, 4));
}

#[test]
fn air_transport_cannot_strand_infantry_on_the_river() {
    let mut s = State::default();
    s.apply(0, Order::Deck(catalog().starters[3].clone()));
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| {
            c.transport
                .is_some_and(|t| catalog().units[t].category == "HEL")
        })
        .unwrap();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card, pos }));
    s.apply(0, Order::Ready);
    s.apply(1, Order::Ready);
    let id = s.units[0].id;
    let water = [-0.10, -0.15].map(|v| v * s.map().size);
    assert!(!s.map().walkable(water));
    s.units[0].pos = water;
    s.step();
    assert!(!order(&mut s, id, Action::Unload));
    s.units[0].hp = 0.;
    s.step();
    assert_eq!(s.units.len(), 1);
    assert!(s.units[0].mounted.is_none() && s.map().walkable(s.units[0].pos));
}

#[test]
fn group_moves_end_in_separate_walkable_positions_inside_the_chosen_zone() {
    let mut s = State::default();
    s.apply(0, Order::Starter);
    let ids = s
        .units
        .iter()
        .filter(|u| u.present())
        .map(|u| u.id)
        .collect::<Vec<_>>();
    let zone = &maps::get(s.map_id).zones[5];
    assert!(s.apply(
        0,
        Order::Command {
            ids: ids.clone(),
            action: Action::Move(zone.pos),
            queue: false
        }
    ));
    let mut destinations = Vec::new();
    for id in ids {
        let unit = &s.units[s.index(id).unwrap()];
        let p = *unit.path.last().unwrap_or_else(|| {
            panic!(
                "unit {id} failed from {:?} to {:?}, nearest ground {:?}",
                unit.pos,
                unit.orders,
                s.map().nearby_ground(zone.pos)
            )
        });
        assert!(inside(p, zone.pos, zone.size));
        assert!(s.map().walkable(p));
        assert!(destinations.iter().all(|&other| distance(other, p) > 5.));
        destinations.push(p);
    }
}

#[test]
fn mixed_selection_applies_special_orders_only_to_eligible_friendly_units() {
    let mut s = squad();
    let (carrier, infantry) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    let ids = [carrier, infantry];
    assert!(s.command(0, &ids, Action::Garrison(0), false));
    assert!(s.units[0].orders.is_empty());
    assert_eq!(s.units[1].orders, vec![Action::Garrison(0)]);
    let mut s = skirmish();
    let before = s.clone();
    let ids = [s.units[0].id, s.units[1].id];
    assert!(!s.command(0, &ids, Action::Stop, false));
    assert_eq!(s, before);
}

#[test]
fn fast_move_fires_without_stopping_or_losing_the_route() {
    let mut s = aa_match("sdf_bastion_mbt", "vanguard_command_squad", [-4900., -50.]);
    s.units[0].pos = [-4900., 0.];
    s.units[0].heading = PI / 2.;
    let action = Action::Fast([-4900., 200.]);
    assert!(order(&mut s, 1, action));
    // Start on course so the gun traverses 180° entirely on the move.
    let ticks = (PI / (s.units[0].data().turret_rate() * STEP)).ceil() as u32;
    for tick in 1..=ticks {
        let before = s.units[0].pos;
        s.step();
        let u = &s.units[0];
        assert_ne!(u.pos, before);
        assert_eq!(u.orders, vec![action]);
        assert_eq!(u.shot.is_some(), tick == ticks, "tick {tick}");
    }
}

#[test]
fn redirecting_fast_move_and_crossing_a_waypoint_keep_the_same_weapon_lock() {
    let start = [-4900., 0.];
    let mut s = aa_match("sdf_trooper", "vanguard_command_squad", start);
    s.units[1].timers.fill(10.); // Keep immediate return fire out of this timing check.
    s.units[0].pos = start;
    assert!(order(&mut s, 1, Action::Fast([-4900., 100.])));
    advance(&mut s, HZ / 2);
    let here = s.units[0].pos;
    assert!(order(&mut s, 1, Action::Fast(here)));
    let next = Action::Fast([-4900., 200.]);
    assert!(s.command(0, &[1], next, true));
    advance(&mut s, HZ / 2);
    assert_eq!(s.units[0].orders, [next]);
    assert!(s.units[0].shot.is_some());
}

#[test]
fn manpads_need_to_stop_and_aim_before_firing() {
    let start = [-4900., 0.];
    let goal = [-4900., 100.];
    for action in [Action::Fast(goal), Action::Reverse(goal)] {
        let mut s = aa_match("sdf_manpads_sf", "vanguard_raven_hunter", start);
        s.units[1].ammo.fill(0);
        s.units[0].pos = start;
        s.units[0].veterancy = 2;
        let ammo = s.units[0].ammo.clone();
        assert!(order(&mut s, 1, action));
        advance(&mut s, 2 * HZ);
        let team = &s.units[0];
        assert_ne!(team.pos, start);
        assert_eq!(team.ammo, ammo, "{action:?}");
        assert!(team.shot.is_none());
        assert_eq!(team.aim, 0);
        assert!(order(&mut s, 1, Action::Move(goal)));
        let stop = s.units[0].pos;
        let lock = s.units[0].data().weapons[0]
            .lock_ticks(&s.units[0], &s.units[1])
            .unwrap();
        assert_eq!(lock, HZ * 8 / 10);
        advance(&mut s, lock - 1);
        assert!(s.units[0].shot.is_none());
        s.step();
        assert_eq!(s.units[0].pos, stop);
        assert!(s.units[0].shot.is_some());
    }
}

#[test]
fn moving_squads_keep_firing_rifles_but_hold_the_heavy_weapon() {
    for name in ["sdf_trooper", "sdf_sniper_team", "vanguard_missile_tank"] {
        let mut s = aa_match(name, "vanguard_command_squad", [-4900., 0.]);
        s.units[1].ammo.fill(0);
        let u = &mut s.units[0];
        u.pos = [-4900., 0.];
        u.heading = PI / 2.;
        let (heavy, light) = if name == "sdf_trooper" {
            (1, 0)
        } else {
            (0, 1)
        };
        let ammo = u.ammo[heavy];
        s.units[1].hp = 10000.;
        assert!(order(&mut s, 1, Action::Fast([-4900., 200.])));
        // The missile tank's 45°/s secondary mount must turn to the rear.
        advance(&mut s, 4 * HZ);
        let u = &s.units[0];
        assert!(u.shot.is_some(), "{name}");
        assert_eq!(u.ammo[heavy], ammo, "{name}");
        assert_eq!(u.weapons[heavy].aim, 0, "{name}");
        assert!(u.weapons[light].aim > 0, "{name}");
        if !u.data().weapons[light].turret {
            assert!(
                u.heading.sin() < -0.999,
                "{name} should face back down the route"
            );
        }
    }
}

fn assert_wheeled_turn(unit: &Unit, pos: Point, heading: f32) {
    let turn = unit.heading - heading;
    let chord = distance(unit.pos, pos);
    let data = unit.data();
    assert!(turn.abs() <= data.turn_rate(unit.veterancy) * STEP + 1e-5);
    assert!(2. * data.min_turn_radius_m() * (turn * 0.5).sin().abs() <= chord + 0.001);
    if chord == 0. {
        assert_eq!(turn, 0.);
    }
}

#[test]
fn a_fixed_gun_on_a_bike_cannot_pivot_to_fire_behind_it_after_stopping() {
    let mut s = aa_match("vanguard_recon_bike", "sdf_command_squad", [-4900., -20.]);
    s.units[0].pos = [-4900., 0.];
    s.units[0].heading = PI / 2.;
    s.units[1].ammo.fill(0);
    let route = Action::Fast([-4900., 200.]);
    assert!(order(&mut s, 1, route));
    advance(&mut s, HZ * 2);
    assert_eq!(s.units[0].orders, [route]);
    assert!(s.units[0].heading.sin() > 0.999);
    assert!(s.units[0].shot.is_none());
    assert!(order(&mut s, 1, Action::Stop));
    advance(&mut s, HZ * 2);
    assert_eq!(s.units[0].drive_speed, 0.);
    assert_eq!(s.units[0].heading, PI / 2.);
    let stopped = (s.units[0].pos, s.units[0].heading);
    advance(&mut s, HZ * 2);
    assert_eq!((s.units[0].pos, s.units[0].heading), stopped);
    assert!(s.units[0].shot.is_none());
    assert!(order(&mut s, 1, Action::Attack(2)));
    for _ in 0..9 * HZ {
        let (pos, heading) = (s.units[0].pos, s.units[0].heading);
        s.step();
        assert_wheeled_turn(&s.units[0], pos, heading);
    }
    assert!(s.units[0].shot.is_some());
    assert!(s.units[0].heading.sin() < -0.99);
}

#[test]
fn return_fire_can_defend_without_canceling_a_move() {
    let mut s = skirmish();
    s.units[1].kind = kind("vanguard_command_squad");
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    let pos = s.units[0].pos;
    s.units[1].pos = pos;
    s.units[1].return_fire = true;
    assert!(order(&mut s, id, Action::ReturnFire(true)));
    let action = Action::Move([pos[0] + 500., pos[1]]);
    assert!(order(&mut s, id, action));
    advance(&mut s, HZ);
    assert!(s.units[0].shot.is_none());
    let before = s.units[0].pos;
    s.units[0].retaliate = Some(enemy);
    // The attacker is now behind the tank. It must traverse during the move.
    advance(&mut s, 5 * HZ);
    assert!(s.units[0].shot.is_none());
    advance(&mut s, 2 * HZ);
    assert!(s.units[0].shot.is_some());
    assert_ne!(before, s.units[0].pos);
    assert_eq!(s.units[0].orders, vec![action]);
    s.units[1].pos = s.map().entries[1][1];
    s.step();
    assert!(s.units[0].retaliate.is_none());
}

#[test]
fn behemoth_keeps_its_hull_rate_when_switching_from_rear_fire_to_fast_move() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    s.units[0].pos = [-4900., 0.];
    assert!(order(&mut s, 1, Action::AttackGround([-5000., 0.])));
    advance(&mut s, HZ);
    let tank = &s.units[0];
    let pivot = tank.heading;
    let offset = tank.weapons[0].bearing.unwrap() - pivot;
    assert!((pivot.to_degrees().abs() - 15.).abs() < 0.01);
    assert!((offset - pivot).abs() < 1e-5);

    // Each order turns back towards the original heading. With no target,
    // the turret keeps its angle relative to the hull.
    for action in [
        Action::Fast([-4800., 0.]),
        Action::Move([-4800., 0.]),
        Action::Reverse([-4950., 0.]),
        Action::Face(Facing::Heading(0.)),
    ] {
        let mut run = s.clone();
        assert!(order(&mut run, 1, action), "{action:?}");
        for tick in 1..=HZ {
            let before = run.units[0].heading;
            run.step();
            let u = &run.units[0];
            let expected = pivot * (1. - tick as f32 * STEP);
            assert!(
                (u.heading - before).abs() <= pivot.abs() * STEP + 1e-5
                    && (u.heading - expected).abs() <= pivot.abs() * STEP + 1e-5,
                "{action:?} tick {tick}"
            );
            let relative = u.weapons[0].bearing.unwrap() - u.heading;
            assert!((relative - offset).abs() < 1e-5, "{action:?} tick {tick}");
        }
    }
}

#[test]
fn stop_brakes_a_moving_tank_over_its_remaining_stopping_distance() {
    for (veterancy, b) in [(0, 5.), (1, 5.25), (2, 5.5)] {
        let mut s = tactical_fixture(&["sdf_behemoth"]);
        s.units[0].veterancy = veterancy;
        s.units[0].pos = [-9000., 0.];
        assert!(order(&mut s, 1, Action::Fast([-8500., 0.])));
        advance(&mut s, 4 * HZ);
        let u = &s.units[0];
        let start = u.pos;
        let mut v = u.drive_speed;

        let stop = v * v / (2. * b);
        assert!(stop > 10.);
        assert!(order(&mut s, 1, Action::Stop));
        for _ in 0..5 * HZ {
            s.step();
            let u = &s.units[0];
            assert!(u.orders.is_empty());
            assert!((u.drive_speed - (v - b * STEP).max(0.)).abs() < 0.001);
            v = u.drive_speed;
        }
        assert!((distance(s.units[0].pos, start) - stop).abs() < 0.05);
    }
}

#[test]
fn tracked_drivers_roll_into_a_final_turn_after_a_straight_waypoint() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    s.units[0].pos = [-9000., 0.];
    assert!(order(&mut s, 1, Action::Fast([-8900., 0.])));
    let dest = [-8750., 0.];
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 1,
            dest,
            movement: Travel::Fast,
            heading: PI / 2.,
            queue: true
        }
    ));
    let mut crossed = false;
    for _ in 0..30 * HZ {
        s.step();
        let u = &s.units[0];
        if u.pos == [-8900., 0.] {
            assert!(u.drive_speed > 20.);
            crossed = true;
        }
        if u.pos == dest {
            assert!(u.heading.sin() > 0.2, "braking turn was skipped");
            break;
        }
    }
    assert!(crossed);
    assert_eq!(s.units[0].pos, dest);
}

#[test]
fn grav_lander_strafes_ten_metres_without_turning_away_from_its_final_heading() {
    for movement in [Travel::Normal, Travel::Fast, Travel::Reverse] {
        for veterancy in 0..=catalog::MAX_VETERANCY {
            let mut s = tactical_fixture(&["sdf_grav_lander"]);
            let heading = PI / 2.;
            let dest = [-8990., 0.];
            let u = &mut s.units[0];
            u.pos = [-9000., 0.];
            u.heading = heading;
            u.veterancy = veterancy;
            assert!(s.apply(
                0,
                Order::MoveFacing {
                    id: 1,
                    dest,
                    movement,
                    heading,
                    queue: false
                }
            ));
            let mut peak = 0_f32;
            for tick in 1..=2 * HZ {
                s.step();
                let u = &s.units[0];
                assert_eq!(
                    u.heading, heading,
                    "{movement:?} rank {veterancy} tick {tick}"
                );
                assert_eq!(u.pos[1], 0.);
                peak = peak.max(u.drive_speed);
                if u.orders.is_empty() {
                    break;
                }
            }
            let u = &s.units[0];
            assert!(peak > 11. && peak < u.data().road_mps() / 3.);
            assert_eq!(u.pos, dest);
            assert_eq!(u.drive_speed, 0.);
            assert!(u.orders.is_empty());
        }
    }
}

#[test]
fn a_small_facing_adjustment_during_a_short_strafe_takes_the_direct_turn() {
    let mut s = tactical_fixture(&["sdf_grav_lander"]);
    let dest = [-8990., 0.];
    let heading = PI / 2.;
    s.units[0].pos = [-9000., 0.];
    s.units[0].heading = heading - 2_f32.to_radians();
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 1,
            dest,
            movement: Travel::Fast,
            heading,
            queue: false
        }
    ));
    for _ in 0..2 * HZ {
        let previous = s.units[0].heading;
        s.step();
        assert!(s.units[0].heading >= previous - 1e-5);
        assert!(s.units[0].heading <= heading + 1e-5);
    }
    assert_eq!(s.units[0].pos, dest);
    assert!((s.units[0].heading - heading).abs() < 1e-5);
}

#[test]
fn hovercraft_only_turn_out_of_a_strafe_to_save_travel_time() {
    for (kind, metres) in [
        ("sdf_grav_lander", 16.),
        ("sdf_grav_lander", 18.1),
        ("sdf_grav_lander", 30.),
        ("vanguard_command_skimmer", 13.),
    ] {
        let mut base = tactical_fixture(&[kind]);
        let heading = PI / 2.;
        base.units[0].pos = [-9000., 0.];
        base.units[0].heading = heading;
        let dest = [-9000. + metres, 0.];
        let mut strafe = base.clone();
        // Plain Reverse keeps the nose fixed, with the same lateral limit.
        assert!(order(&mut strafe, 1, Action::Reverse(dest)));
        let mut planned = base;
        assert!(planned.apply(
            0,
            Order::MoveFacing {
                id: 1,
                dest,
                movement: Travel::Fast,
                heading,
                queue: false
            }
        ));
        let run = |mut state: State| {
            let mut turned = false;
            for tick in 1..=4 * HZ {
                state.step();
                let u = &state.units[0];
                let aligned = (u.heading - heading).abs() < 1e-5;
                turned |= !aligned;
                if u.pos == dest && u.drive_speed == 0. && aligned {
                    return (tick, turned);
                }
            }
            panic!("failed to stop facing the requested direction after {metres} m");
        };
        let (fixed_ticks, fixed_turned) = run(strafe);
        assert!(!fixed_turned);
        let (ticks, turned) = run(planned);
        assert!(ticks <= fixed_ticks);
        assert_eq!(turned, ticks < fixed_ticks, "{kind} at {metres} m");
        if metres == 30. {
            assert!(turned);
        }
    }
}

#[test]
fn skimmer_blends_side_thrust_with_acceleration_and_the_braking_turn() {
    let mut s = tactical_fixture(&["vanguard_command_skimmer"]);
    let u = &mut s.units[0];
    u.pos = [-9000., 0.];
    u.heading = PI / 2.;
    let data = u.data();
    let dest = [-8650., 0.];
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 1,
            dest,
            movement: Travel::Fast,
            heading: PI / 2.,
            queue: false
        }
    ));
    let mut peak = 0_f32;
    for tick in 1..20 * HZ {
        let u = &s.units[0];
        let (x, speed, angle) = (u.pos[0], u.drive_speed, u.heading);
        s.step();
        let u = &s.units[0];
        let lateral = (u.pos[0] - x) * angle.sin().abs() / STEP;
        assert!(
            lateral <= data.road_mps() / 3. + 0.06,
            "tick {tick}, lateral {lateral}"
        );
        assert!(
            speed - u.drive_speed <= data.braking_mps2 * STEP + 0.002,
            "tick {tick} at {x} speed {speed} to {} at {:?}",
            u.drive_speed,
            u.pos
        );
        assert!(u.drive_speed - speed <= data.acceleration_mps2 * STEP + 0.002);
        if tick == 1 {
            assert!(u.pos[0] > x && u.heading < angle);
        }
        peak = peak.max(u.drive_speed);
        if u.pos == dest {
            assert!(u.heading.sin() > 0.999);
            break;
        }
    }
    assert!((data.road_mps() - peak).abs() < 0.01);
    assert_eq!(s.units[0].pos, dest);
}

#[test]
fn facing_is_part_of_the_approach_in_both_gears() {
    for id in [
        "sdf_behemoth",
        "vanguard_command_skimmer",
        "sdf_trooper",
        "sdf_grav_lander",
    ] {
        for movement in [Travel::Fast, Travel::Reverse] {
            let mut s = tactical_fixture(&[id]);
            let start = [-8000., 0.];
            let dest = [-8000., 120.];
            let u = &mut s.units[0];
            u.pos = start;
            u.heading = if movement == Travel::Reverse {
                -PI / 2.
            } else {
                PI / 2.
            };
            let heading = 0.;
            assert!(s.apply(
                0,
                Order::MoveFacing {
                    id: 1,
                    dest,
                    movement,
                    heading,
                    queue: false
                }
            ));
            let mut arrival = None;
            for tick in 0..75 * HZ {
                let prev = s.units[0].heading;
                s.step();
                let u = &s.units[0];
                assert!(
                    (u.heading - prev).abs() <= u.data().turn_rate(u.veterancy) * STEP + 1e-5,
                    "{id}"
                );
                if u.pos == dest && arrival.is_none() {
                    arrival = Some(tick);
                    assert!(
                        u.heading.cos() > 0.2,
                        "{id} arrived without starting its final turn {:?} {tick} {}",
                        movement,
                        u.heading.to_degrees()
                    );
                    assert_eq!(u.drive_speed, 0.);
                }
                if u.orders.is_empty() {
                    break;
                }
            }
            assert!(
                arrival.is_some() && s.units[0].orders.is_empty(),
                "{id} {:?}",
                s.units[0].pos
            );
            assert!(s.units[0].heading.cos() > 0.99999);
        }
    }
}

#[test]
fn behemoth_rolls_out_of_a_rear_turn_then_completes_its_queued_facing() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    let start = [-4900., 0.];
    s.units[0].pos = start;
    let dest = [-4950., 0.];
    let heading = PI / 2.;
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 1,
            movement: Travel::Fast,
            dest,
            heading,
            queue: false,
        }
    ));
    let mut excursion = 0_f32;
    // Pivoting first, then driving the 50 m leg and finally facing
    // north would need 12 + 7.30 + 6 seconds.
    let mut moving_turn = false;
    for _ in 0..25 * HZ {
        let (old, heading) = (s.units[0].pos, s.units[0].heading);
        s.step();
        let tank = &s.units[0];
        let turn = (tank.heading - heading).abs();
        assert!(turn <= tank.data().turn_rate(0) * STEP + 1e-5);
        let step = glam::Vec2::from(tank.pos) - glam::Vec2::from(old);
        if step.length() > 0.001 {
            assert!(step.dot(glam::Vec2::from_angle(tank.heading)) + 0.001 > 0.999 * step.length());
            moving_turn |= turn > 0.001;
        }
        excursion = excursion.max(tank.pos[1].abs());
        if tank.orders.is_empty() {
            break;
        }
    }
    assert!(moving_turn && excursion > 1.);
    assert_eq!(s.units[0].pos, dest);
    assert!(s.units[0].heading.sin() > 0.99999);
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn narrow_bridge_requires_a_driven_three_point_turn_instead_of_a_pivot() {
    use glam::Vec2;
    for (id, offset) in [
        ("sdf_wheeled_apc_mk1", 0.),
        ("support_truck_heavy", 0.),
        ("support_truck_heavy", -5.),
    ] {
        let mut s = tactical_fixture(&[id]);
        s.units[0].pos = [-2200., offset];
        let goal = [-2260., offset];
        assert!(order(&mut s, 1, Action::Fast(goal)));
        let mut gears = Vec::new();
        for _ in 0..15 * HZ {
            let (pos, before) = (s.units[0].pos, s.units[0].heading);
            s.step();
            let u = &s.units[0];
            assert_wheeled_turn(u, pos, before);
            assert!(s.map().segment_open(pos, u.pos));
            let step = Vec2::from(u.pos) - Vec2::from(pos);
            let axis = Vec2::from_angle((u.heading + before) * 0.5);
            assert!(step.perp_dot(axis).abs() < 0.001);
            let forward = step.dot(axis) > 0.;
            if !forward && step != Vec2::ZERO && gears.len() >= 2 {
                assert!(
                    movement::wheels::plan(
                        s.map(),
                        pos,
                        before,
                        goal,
                        None,
                        u.data().min_turn_radius_m()
                    )
                    .is_none(),
                    "{id} at offset {offset} kept backing up with a clear exit at {pos:?}"
                );
            }
            if step != Vec2::ZERO && gears.last() != Some(&forward) {
                if gears.len() == 3 {
                    assert!(
                        before.sin().abs() > 0.2,
                        "should finish the turn driving forward"
                    );
                }
                gears.push(forward);
            }
            if u.orders.is_empty() {
                break;
            }
        }
        assert_eq!(s.units[0].pos, goal, "{id}");
        if offset == 0. {
            // There is already space to continue the forward arc.
            assert_eq!(gears, [false, true], "{id}");
        } else {
            // Near the edge the truck has to back up a little further.
            assert_eq!(gears, [false, true, false, true], "{id}");
        }
    }
}

#[test]
fn a_truck_checks_the_forward_arc_for_traffic_before_leaving_reverse() {
    use glam::Vec2;
    let mut s = tactical_fixture(&["support_truck_heavy", "sdf_transport_truck"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2220., -13.9];
    let goal = [-2260., 0.];
    assert!(order(&mut s, 1, Action::Fast(goal)));
    // The parked truck is clear of the straight line to the waypoint, but
    // occupies the inside of the forward arc after the first two legs.
    // Each 60° arc starts and ends at rest. Both gears reach the corner
    // speed, so add half the acceleration and braking time to each arc.
    let truck = s.units[0].data();
    let cap = truck.min_turn_radius_m() * truck.turn_rate(0);
    let seconds = (PI / 3.) / truck.turn_rate(0)
        + 0.5 * cap * (truck.acceleration_mps2.recip() + truck.braking_mps2.recip());
    let expected = 2. * seconds * HZ as f32;
    let mut elapsed = 0;
    while elapsed < expected.ceil() as u32 + 2 {
        s.step();
        elapsed += 1;
        if s.units[0].heading < -PI / 2. && s.units[0].drive_speed == 0. {
            break;
        }
    }
    assert!((elapsed as f32 - expected).abs() <= 2.);
    assert_eq!(s.units[0].drive_speed, 0.);
    let (pos, heading) = (s.units[0].pos, s.units[0].heading);
    assert!((heading.to_degrees() + 120.).abs() < 0.01);
    s.step();
    let motion = Vec2::from(s.units[0].pos) - Vec2::from(pos);
    assert!(motion.dot(Vec2::from_angle(heading)) < 0.);
    for _ in 0..12 * HZ {
        s.step();
        assert!(distance(s.units[0].pos, s.units[1].pos) >= 8.);
        if s.units[0].orders.is_empty() {
            break;
        }
    }
    assert_eq!(s.units[0].pos, goal);
}

#[test]
fn wheeled_facing_orders_follow_steering_arcs_to_the_requested_pose() {
    use glam::Vec2;
    for movement in [None, Some(Travel::Fast), Some(Travel::Reverse)] {
        let mut s = tactical_fixture(&["sdf_wheeled_apc_mk1"]);
        let start = [-4900., 0.];
        s.units[0].pos = start;
        let radius = s.units[0].data().min_turn_radius_m();
        let sign = if movement == Some(Travel::Reverse) {
            -1.
        } else {
            1.
        };
        let (dest, heading) = if let Some(movement) = movement {
            let dest = [start[0] + sign * 40., 0.];
            let heading = PI / 2.;
            assert!(s.apply(
                0,
                Order::MoveFacing {
                    id: 1,
                    movement,
                    dest,
                    heading,
                    queue: false,
                }
            ));
            (dest, heading)
        } else {
            assert!(order(&mut s, 1, Action::Face(Facing::Heading(PI))));
            (start, PI)
        };
        let mut excursion = 0_f32;
        for _ in 0..15 * HZ {
            let (pos, before) = (s.units[0].pos, s.units[0].heading);
            s.step();
            let apc = &s.units[0];
            assert_wheeled_turn(apc, pos, before);
            let delta = Vec2::from(apc.pos) - Vec2::from(pos);
            let turn = apc.heading - before;
            // The chord of each turn follows its midpoint tangent. Allow
            // a millimetre for rounding at the ends of the segment.
            let tangent = Vec2::from_angle(before + turn * 0.5) * sign;
            assert!(delta.dot(tangent) + 0.001 >= delta.length() * 0.999);
            excursion = excursion.max(apc.pos[1].abs());
            if apc.orders.is_empty() {
                break;
            }
        }
        let apc = &s.units[0];
        assert!(apc.orders.is_empty(), "{movement:?} at {:?}", apc.pos);
        assert!(excursion > radius * 0.5, "{movement:?}");
        assert_eq!(apc.pos, dest);
        assert!((apc.heading - heading).cos() > 0.99999);
    }
}

#[test]
fn wheeled_apc_fires_to_the_rear_without_turning_its_parked_hull() {
    let mut s = tactical_fixture(&["sdf_wheeled_apc_mk1"]);
    let start = [-4900., 0.];
    s.units[0].pos = start;
    s.units[0].timers = vec![0.];
    assert!(order(&mut s, 1, Action::AttackGround([-5000., 0.])));
    let step = s.units[0].data().turret_rate() * STEP;
    let ticks = (PI / step).round() as u32;
    for tick in 1..=ticks {
        s.step();
        let apc = &s.units[0];
        assert_eq!(apc.pos, start);
        assert_eq!(apc.heading, 0.);
        assert!((apc.weapons[0].bearing.unwrap().abs() - step * tick as f32).abs() < 1e-5);
        assert_eq!(apc.shot.is_some(), tick == ticks);
    }
}

#[test]
fn move_stops_to_engage_but_fast_move_keeps_its_steering() {
    let mut s = aa_match("sdf_bastion_mbt", "vanguard_command_squad", [-5000., 0.]);
    s.units[0].pos = [-4900., 0.];
    s.units[1].ammo.fill(0);
    let start = s.units[0].pos;
    let goal = [-4900., 200.];
    assert!(order(&mut s, 1, Action::Move(goal)));
    let path = s.units[0].path.clone();
    advance(&mut s, HZ);
    let u = &s.units[0];
    assert_eq!(u.pos, start);
    assert_eq!(u.path, path);
    assert!(u.weapons[0].pivoting);
    let rate = u.data().turn_rate(u.veterancy);
    assert!((u.heading + rate).abs() < 1e-5);

    let route = Action::Fast(goal);
    assert!(order(&mut s, 1, route));
    advance(&mut s, HZ);
    let u = &s.units[0];
    assert_eq!(u.orders, [route]);
    assert_eq!(u.pos, start);
    assert!(u.heading.abs() < 1e-5);
    assert!(!u.weapons[0].pivoting);
    advance(&mut s, 3 * HZ);
    assert!(s.units[0].heading.sin() > 0.99);
    s.step();
    assert!(s.units[0].pos[1] > 0.);
}

#[test]
fn reverse_turns_do_not_delay_turret_return_fire() {
    let mut s = aa_match("sdf_bastion_mbt", "vanguard_command_squad", [-4900., -50.]);
    s.units[0].pos = [-4900., 0.];
    assert!(order(&mut s, 1, Action::ReturnFire(true)));
    assert!(order(&mut s, 1, Action::Reverse([-4900., 100.])));
    // The gun is already on target when the hull begins to reverse.
    s.units[0].weapons = vec![
        WeaponState {
            bearing: Some(-PI / 2.),
            ..Default::default()
        };
        2
    ];
    s.units[0].retaliate = Some(2);
    advance(&mut s, HZ / 2 - 1);
    assert!(s.units[0].shot.is_none());
    s.step();
    assert!(s.units[0].shot.is_some());
    let tank = &s.units[0];
    assert_eq!(tank.pos, [-4900., 0.]);
    assert!((tank.heading + tank.data().turn_rate(0) * 0.5).abs() < 1e-5);
    assert!((tank.weapons[0].bearing.unwrap() + PI / 2.).abs() < 1e-5);
    advance(&mut s, 3 * HZ);
    let tank = &s.units[0];
    let route = glam::Vec2::new(-4900., 100.) - glam::Vec2::from(tank.pos);
    assert!(tank.pos[1] > 0.);
    assert!(glam::Vec2::from_angle(tank.heading).dot(route.normalize()) < -0.99999);
}

#[test]
fn hidden_contacts_drop_their_chase_route_from_the_local_snapshot() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    let pos = s.units[1].pos;
    s.units[1].pos = s.units[0].pos;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    s.units[0].path = vec![s.units[1].pos];
    s.units[1].pos = pos;
    assert!(s.apply(1, Order::Buy { card: 0, pos }));
    assert!(!s.deliveries.is_empty());
    let view = s.for_seat(0);
    assert!(view.units[0].orders.is_empty());
    assert!(view.units[0].path.is_empty());
    assert_eq!(view.units.len(), 1);
    assert!(view.deliveries.is_empty());
    assert_eq!(view.credits[1], 0);
    assert!(view.remaining[1].is_empty());
}

#[test]
fn relay_announces_the_same_site_at_two_and_one_minutes_before_each_opening() {
    let mut s = playing();
    for minute in [10, 20, 30, 40] {
        let opens = minute * 60 * HZ;
        s.tick = opens - 120 * HZ - 1;
        s.score();
        assert!(s.relay.is_none());
        s.tick += 1;
        s.score();
        if minute == 40 {
            assert!(s.relay.is_none());
            break;
        }
        let announced = s.relay.clone().expect("even tied games get a relay");
        assert_eq!(announced.opens, opens);
        for seconds in [60, 1, 0] {
            s.tick = opens - seconds * HZ;
            s.score();
            assert_eq!(s.relay.as_ref().unwrap().pos, announced.pos);
            assert_eq!(s.relay.as_ref().unwrap().held, 0);
        }
        s.tick = opens + 300 * HZ;
        s.score();
        assert!(s.relay.is_none());
    }
}

#[test]
fn relay_counts_opposite_corners_of_the_440_metre_square() {
    let mut s = skirmish();
    s.tick = RELAY_INTERVAL_TICKS - RELAY_WARNING_TICKS;
    s.score();
    let site = s.relay.clone().unwrap();
    let [x, y] = site.pos;
    s.tick = site.opens + 1;
    s.units[0].pos = [x - 220., y + 220.];
    s.units[1].pos = [x + 221., y - 220.];
    s.score();
    assert_eq!(s.relay.as_ref().unwrap().held, 1);
    s.tick += 1;
    s.units[1].pos[0] = x + 220.;
    s.score();
    assert!(s.relay.as_ref().unwrap().contested);
    assert_eq!(s.relay.as_ref().unwrap().held, 1);
    s.tick += 1;
    s.units[0].pos[1] = y + 221.;
    s.score();
    assert_eq!(s.relay.as_ref().unwrap().side, Some(1));
}

#[test]
fn relay_requires_an_uncontested_hold_after_the_warning() {
    let mut s = skirmish();
    // By the warning, the trailing team has advanced within reach of a relay.
    s.units[0].pos = [-0.30 * s.map().size, 0.];
    s.scores = [0, 43];
    s.tick = RELAY_INTERVAL_TICKS - RELAY_WARNING_TICKS - 1;
    for u in &mut s.units {
        u.return_fire = true;
    }
    s.step();
    let site = s.relay.clone().unwrap();
    assert_eq!(site.opens, s.tick + 120 * HZ);
    assert_eq!(site.until, site.opens + 300 * HZ);
    s.units[0].pos = site.pos;
    advance(&mut s, 120 * HZ);
    assert_eq!(s.relay.as_ref().unwrap().held, 0);
    advance(&mut s, 10 * HZ);
    let prev = s.units[1].pos;
    s.units[1].pos = site.pos;
    advance(&mut s, 5 * HZ);
    assert!(s.relay.as_ref().unwrap().contested);
    assert_eq!(s.relay.as_ref().unwrap().held, 10 * HZ);
    s.units[1].pos = prev;
    advance(&mut s, 5 * HZ);
    assert_eq!(s.scores, [0, 43]);
    assert_eq!(s.map().zones[5].pos[0], -500.);
    advance(&mut s, 15 * HZ);
    assert_eq!(s.for_seat(1).zone_offset_metres(), -250);
    advance(&mut s, 15 * HZ + RELAY_RESULT_TICKS);
    assert!(s.relay.is_none());
    assert_eq!(s.for_seat(1).zone_offset_metres(), -500);
    assert_eq!(maps::get(0).zones[5].pos[0], 0.);
}

#[test]
fn relay_always_spawns_in_trailing_inner_quarter_and_shifts_all_zones() {
    for id in 0..maps::COUNT {
        let map = maps::get(id);
        for team in [0, 1] {
            let mut s = State::default();
            assert!(s.apply(
                0,
                Order::Setup {
                    map: id,
                    difficulty: 1
                }
            ));
            s.scores[1 - team] = 20;
            s.tick = RELAY_INTERVAL_TICKS - RELAY_WARNING_TICKS;
            s.score();
            let site = s.relay.clone().expect("relay even without a nearby runner");
            let half = RELAY_SIZE / 2.;
            assert!((half..=map.size * 0.25 - half).contains(&(site.pos[0] * sign(team))));
            assert!(map.zones.iter().all(|zone| !inside(
                site.pos,
                zone.pos,
                zone.size.map(|d| d + RELAY_SIZE)
            )));
            assert!(
                map.entries
                    .iter()
                    .flatten()
                    .all(|&gate| map.route(gate, site.pos, false).last() == Some(&site.pos))
            );
            s.units.push(Unit {
                id: 1,
                team,
                kind: kind("sdf_trooper"),
                hp: 4.,
                pos: site.pos,
                ..Default::default()
            });
            s.tick = site.opens;
            for _ in 0..RELAY_HOLD_TICKS {
                s.tick += 1;
                s.score();
            }
            for (a, b) in map.zones.iter().zip(s.map().zones.iter()) {
                assert_eq!(
                    b.pos,
                    [a.pos[0] + 500. * sign(team), a.pos[1]],
                    "{} {}",
                    map.name,
                    a.name
                );
                assert_eq!((b.size, b.points), (a.size, a.points));
                assert!(inside(b.objective, b.pos, b.size));
                for gate in map.entries.iter().flatten() {
                    for fast in [false, true] {
                        assert_eq!(
                            map.route(*gate, b.objective, fast).last(),
                            Some(&b.objective),
                            "{} {} team {team}",
                            map.name,
                            b.name
                        );
                    }
                }
                assert!(b.pos[0].abs() + b.size[0] * 0.5 <= map.size * 0.5);
            }
        }
    }
}

#[test]
fn repeated_relay_pulls_have_reachable_objectives_in_both_directions() {
    for id in 0..maps::COUNT {
        for shift in -MAX_RELAY_SHIFTS..=MAX_RELAY_SHIFTS {
            let map = maps::match_map(id, shift);
            for (z, base) in map.zones.iter().zip(maps::get(id).zones.iter()) {
                assert_eq!(z.pos[0], base.pos[0] + f32::from(shift) * 500.);
                assert!(z.pos[0].abs() + z.size[0] * 0.5 <= map.size * 0.5);
                assert!(inside(z.objective, z.pos, z.size));
                for &start in map.entries.iter().flatten() {
                    for fast in [false, true] {
                        assert_eq!(
                            map.route(start, z.objective, fast).last(),
                            Some(&z.objective),
                            "{} {} {shift}",
                            map.name,
                            z.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn successive_relays_stack_and_opposite_claims_reverse_one_pull() {
    let mut s = playing();
    for (minute, team, expected) in [(10, 0, -1), (20, 0, -2), (30, 1, -1)] {
        s.scores = if minute == 10 {
            [0, 0]
        } else if team == 0 {
            [1, 2]
        } else {
            [2, 1]
        };
        s.tick = minute * 60 * HZ - RELAY_WARNING_TICKS;
        s.score();
        let relay = s.relay.clone().unwrap();
        assert!(relay.can_pull(team));
        assert_eq!(relay.can_pull(1 - team), minute == 10);
        s.units = vec![Unit {
            id: 1,
            team,
            kind: kind("sdf_trooper"),
            pos: relay.pos,
            hp: 4.,
            ..Default::default()
        }];
        s.tick = relay.opens;
        for _ in 0..RELAY_HOLD_TICKS {
            s.tick += 1;
            s.score();
        }
        assert_eq!(s.zone_shift, expected);
        s.tick += RELAY_SLIDE_TICKS + RELAY_RESULT_TICKS;
        s.score();
        assert!(s.relay.is_none());
        assert_eq!(s.map().zones[5].pos[0], f32::from(expected) * 500.);
    }
}

#[test]
fn relay_denial_leaves_the_board_intact_even_when_the_lead_changes() {
    let mut s = skirmish();
    s.tick = RELAY_INTERVAL_TICKS - RELAY_WARNING_TICKS;
    s.scores = [0, 10];
    s.score();
    let site = s.relay.clone().unwrap();
    s.units[1].pos = site.pos;
    s.scores = [20, 10];
    s.tick = site.opens;
    for _ in 0..RELAY_HOLD_TICKS {
        s.tick += 1;
        s.score();
    }
    assert!(s.relay.as_ref().unwrap().resolved);
    assert_eq!(s.relay.as_ref().unwrap().until, s.tick + 5 * HZ);
    assert_eq!(s.scores, [20, 10]);
    assert_eq!(s.zone_shift, 0);
    assert_eq!(s.map().zones[5].pos[0], 0.);
}

#[test]
fn relay_moves_capture_edges_over_thirty_seconds_and_preserves_ownership() {
    let mut s = playing();
    s.scores = [0, 80];
    s.tick = RELAY_INTERVAL_TICKS - RELAY_WARNING_TICKS;
    s.score();
    let site = s.relay.as_mut().unwrap();
    site.held = RELAY_HOLD_TICKS - 1;
    site.side = Some(0);
    s.tick = site.opens + 16 * HZ;
    assert!(s.tick.is_multiple_of(SCORE_TICKS));
    s.units.push(Unit {
        id: 1,
        kind: kind("sdf_trooper"),
        pos: site.pos,
        hp: 4.,
        ..Default::default()
    });
    let zone = &maps::get(0).zones[5];
    s.zones[5].owner = Some(1);
    for team in [0, 1] {
        s.units.push(Unit {
            id: team as u32 + 2,
            team,
            kind: kind("sdf_bastion_commander"),
            hp: 10.,
            pos: [sign(team) * zone.size[0] * 0.5 - 250., zone.pos[1]],
            ..Default::default()
        });
    }
    s.terrain.dig([0., 0.], 10., [true, true]);
    assert!(s.map().cleared([0., 0.]));
    s.score();
    assert_eq!(s.zone_offset_metres(), 0);
    assert!(s.map().cleared([0., 0.]));
    assert_eq!(s.zones[5].owner, Some(1));
    assert_eq!(s.zones[5].capturing, None);
    assert_eq!(s.scores, [0, 80 + zone.points]);
    let start = s.tick;
    s.tick = start + 15 * HZ;
    s.score();
    assert_eq!(s.zone_offset_metres(), -250);
    assert!(s.zones[5].contested);
    s.tick += 1;
    s.score();
    assert_eq!(s.zones[5].capturing, Some(0));
    assert!(!s.zones[5].contested);
    for _ in 1..CAPTURE_TICKS {
        s.tick += 1;
        s.score();
    }
    assert_eq!(s.zones[5].owner, Some(0));
    s.tick = start + 30 * HZ;
    s.score();
    assert_eq!(s.zone_offset_metres(), -500);
    assert!(s.map().cleared([0., 0.]));
}

#[test]
fn an_unbeatable_lead_below_target_still_plays_to_the_limit() {
    let mut s = playing();
    s.tick = s.duration() - SCORE_TICKS - 1;
    s.scores = [0, 1_999];
    s.step();
    assert_eq!(s.phase, Phase::Playing);
    advance(&mut s, SCORE_TICKS);
    assert_eq!(s.phase, Phase::Finished);
    assert_eq!(s.winner, Some(1));
}

#[test]
fn first_payout_reaching_or_passing_2000_wins() {
    for flags in 1..=2 {
        let mut s = playing();
        s.tick = SCORE_TICKS - 1;
        s.scores = [1_999, 1_999];
        for zone in &mut s.zones[..flags] {
            zone.owner = Some(0);
        }
        s.step();
        assert!(s.scores[0] >= 2_000);
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.winner, Some(0));
    }
}

#[test]
fn simultaneous_payouts_at_target_use_both_final_scores() {
    for winner in [None, Some(1)] {
        let mut s = playing();
        s.tick = SCORE_TICKS - 1;
        for team in 0..2 {
            s.zones[team].owner = Some(team);
            s.scores[team] = 2_000 - s.map().zones[team].points;
        }
        s.zones[2].owner = winner;
        s.step();
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.winner, winner);
    }
}

#[test]
fn cpu_uses_the_full_role_based_deployment_budget_with_seeded_positions() {
    let mut a = State::default();
    let mut b = a.clone();
    b.rng = 200;
    a.bot(0);
    b.bot(0);
    let p = a
        .units
        .iter()
        .filter(|u| u.mounted.is_none())
        .map(|u| u.pos)
        .collect::<Vec<_>>();
    let q = b
        .units
        .iter()
        .filter(|u| u.mounted.is_none())
        .map(|u| u.pos)
        .collect::<Vec<_>>();
    assert_ne!(p, q);
    assert!(a.credits[0] < 100);
    for deck in &catalog().starters {
        for map in 0..maps::COUNT {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            assert!(s.apply(0, Order::Deck(deck.clone())));
            s.bot(0);
            assert!(
                s.units.iter().any(|u| u.data().commander),
                "{} {map}",
                deck.id
            );
            assert!(s.units.len() >= 8 && s.units.iter().all(|u| s.deployable(0, u.card, u.pos)));
        }
    }
}

#[test]
fn fast_order_drives_the_highway_and_beats_the_cross_country_trip() {
    let mut s = State::default();
    let map = maps::get(s.map_id);
    let start = map.entries[0][1];
    let end = [0., 0.];
    assert!(s.apply(
        0,
        Order::Buy {
            card: 0,
            pos: start
        }
    ));
    let id = s.units[0].id;
    let mut trip = |action| {
        s.units[0].pos = start;
        assert!(order(&mut s, id, action));
        let unit = &mut s.units[0];
        let mut ticks = 0;
        while !unit.path.is_empty() {
            if matches!(action, Action::Fast(_)) {
                assert!(map.highway(unit.pos), "left the road at {:?}", unit.pos);
            }
            unit.move_tick(map, false);
            ticks += 1;
            assert!(ticks < 60 * 60 * HZ);
        }
        assert_eq!(unit.pos, end);
        ticks
    };
    let normal = trip(Action::Move(end));
    let fast = trip(Action::Fast(end));
    eprintln!("normal {normal} ticks, fast {fast} ticks");
    assert!(fast < normal);
}

#[test]
fn transport_truck_drives_at_catalogue_kilometres_per_hour() {
    let map = maps::get(0);
    let seconds = 24;
    for (z, kmh) in [(0., 120.), (80., 50.)] {
        // Keep the entire requested leg clear, including the small runout
        // that lets the truck brake after the measured cruise.
        let start = [-8400., z];
        let end = [start[0] + kmh * seconds as f32 / 3.6 + 75., z];
        assert!(map.segment_open(start, end));
        let mut truck = Unit {
            kind: kind("sdf_transport_truck"),
            pos: start,
            drive_speed: kmh / 3.6,
            path: vec![end],
            ..Default::default()
        };
        for _ in 0..seconds * HZ {
            assert_eq!(map.paved(truck.pos), z == 0.);
            truck.move_tick(map, false);
        }
        let metres = distance(start, truck.pos);
        let actual_kmh = metres / 1000. * 3600. / seconds as f32;
        assert!(
            (actual_kmh - kmh).abs() < 0.01,
            "expected {kmh} km/h, got {actual_kmh}"
        );
    }
}

#[test]
fn ground_speed_changes_at_the_pavement_edge_even_within_the_causeway_band() {
    let map = maps::get(0);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_armored_transport")
        .unwrap();
    assert!(!map.ground([-2200., 100.]));
    for (z, paved) in [(0., true), (10., true), (12., false), (13., false)] {
        for reverse in [false, true] {
            let start = [-2200., z];
            assert!(map.road(start));
            let mut unit = Unit {
                kind,
                pos: start,
                heading: if reverse { PI } else { 0. },
                path: vec![[-1800., z]],
                veterancy: 1,
                ..Default::default()
            };
            let data = unit.data();
            let pace = if paved {
                data.road_mps()
            } else {
                data.field_mps()
            };
            let step =
                pace * STEP * (1. + 0.2 * data.veterancy_bonus) * if reverse { 0.5 } else { 1. };
            unit.drive_speed = step / STEP;
            unit.move_tick(map, reverse);
            assert!(
                (distance(start, unit.pos) - step).abs() < 0.001,
                "z={z}, reverse={reverse}"
            );
        }
    }
}

#[test]
fn repeating_slots_cycle_after_the_last_release_in_the_clip() {
    let mut s = skirmish();
    s.units[1].kind = kind("vanguard_command_squad");
    let enemy = s.units[1].id;
    let id = s.units[0].id;
    s.units[1].pos = s.units[0].pos;
    s.units[1].return_fire = true;
    s.units[1].born = 1;
    s.units[0].ammo[1] = 1;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    advance(&mut s, HZ / 2);
    assert_eq!(s.units[0].ammo[1], s.units[0].data().weapons[1].ammo);
    assert!(s.units[0].timers[1] > 0.);
}

#[test]
fn additional_commanders_have_separate_income_orders_and_rematch_sides() {
    let mut s = State::default();
    let deck = catalog().starters[2].clone();
    assert!(!s.add_cpu(2, deck.clone(), 0));
    assert!(!s.add_cpu(0, deck.clone(), 3));
    assert!(!s.add_cpu(0, Deck::default(), 2));
    assert!(s.add_cpu(0, deck.clone(), 2));
    assert!(s.add_cpu(1, deck.clone(), 1));
    assert!(s.add_cpu(0, deck.clone(), 1));
    assert!(s.add_cpu(0, deck.clone(), 0));
    assert!(s.add_cpu(0, deck.clone(), 2));
    assert!(!s.add_cpu(0, deck.clone(), 2));
    assert_eq!(s.credits, [START_CREDITS; 2]);
    assert!(s.cpu.iter().all(|c| c.credits < START_CREDITS));
    let id = s.units.iter().find(|u| u.owner == 2).unwrap().id;
    assert!(!order(&mut s, id, Action::Stop));
    assert!(s.apply(0, Order::Starter));
    assert!(s.apply(0, Order::ResetPlan));
    assert!(s.units.iter().all(|u| u.owner >= 2));
    assert!(s.for_seat(1).units.iter().all(|u| u.team == 1));
    assert!(s.for_seat(1).cpu[0].remaining.is_empty());
    s.apply(0, Order::Ready);
    assert!(!s.add_cpu(1, deck.clone(), 1));
    s.apply(1, Order::Ready);
    s.step();
    assert!(s.units.iter().any(|u| u.owner == 2 && !u.orders.is_empty()));
    assert!(!order(&mut s, id, Action::Stop));
    let funds = s.cpu[0].credits;
    s.tick = INCOME_TICKS - 1;
    s.step();
    assert_eq!(s.cpu[0].credits, funds + INCOME);
    s.step();
    assert!(s.cpu[0].credits < funds + INCOME);
    assert!(s.deliveries.iter().any(|d| d.owner == 2));
    assert!(s.for_seat(0).deliveries.is_empty());
    advance(&mut s, 3 * HZ);
    assert!(s.units.iter().any(|u| u.owner == 2 && u.born > 0));
    s.apply(0, Order::Forfeit);
    s.apply(0, Order::Rematch);
    s.apply(1, Order::Rematch);
    assert_eq!(s.cpu.len(), 5);
    assert_eq!(s.cpu[0].team, 1);
    assert_eq!(s.cpu[0].deck, deck);
    assert!(s.units.iter().any(|u| u.owner == 2 && u.team == 1));
}

#[test]
#[ignore = "runs a five versus five skirmish to the end, use --release"]
fn all_ten_commanders_finish_and_field_their_own_cards() {
    let mut s = State::default();
    for team in 0..2 {
        for index in 0..4 {
            assert!(s.add_cpu(
                team,
                catalog().starters[team * 4 + index].clone(),
                index % 3
            ));
        }
    }
    let mut peak = 0;
    let mut seen = [false; 10];
    while s.phase != Phase::Finished {
        s.bot(0);
        s.bot(1);
        s.step();
        peak = peak.max(s.units.len());
        if s.tick.is_multiple_of(HZ) {
            for u in &s.units {
                assert_eq!(s.side(u.owner), u.team);
                if u.train() {
                    let manifest = s.train_for(u.owner).unwrap();
                    assert_eq!(manifest.engine, Some(u.id));
                    assert!(manifest.cargo.iter().all(|d| d.owner == u.owner));
                    continue;
                }
                seen[u.owner] = true;
                let c = s.account(u.owner).0.cards[u.card];
                assert!(u.kind == c.unit || Some(u.kind) == c.transport);
            }
            for seat in 0..2 {
                assert!(s.for_seat(seat).inbound().all(|d| d.owner == seat));
            }
        }
        assert!(s.tick <= s.duration());
    }
    eprintln!(
        "5v5, t={}s, score {:?}, kills {:?}, peak units {peak}",
        s.tick / HZ,
        s.scores,
        s.kills
    );
    assert_eq!(seen, [true; 10]);
    assert!(s.scores.iter().all(|&score| score > 0));
}

#[test]
fn armed_mechanized_carriers_escort_while_other_drivers_prioritize_travel() {
    let mut s = State::default();
    s.bot(0);
    s.bot(1);
    s.bot(0);
    s.bot(1);
    for team in 0..2 {
        let u = s
            .units
            .iter()
            .find(|u| {
                u.team == team
                    && s.units
                        .iter()
                        .any(|v| v.mounted == Some(u.id) && !v.data().commander)
                    && !u.data().weapons.is_empty()
            })
            .unwrap();
        if team == 0 {
            assert!(matches!(u.orders.first(), Some(Action::Move(_))));
        } else {
            assert!(matches!(u.orders.first(), Some(Action::Fast(_))));
        }
    }
}

#[test]
fn persistent_trench_survives_exit_reuse_and_destruction() {
    let mut s = squad();
    let (carrier, id) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    assert!(!order(&mut s, carrier, Action::DigIn));
    let pos = s.units[1].pos;
    let b = s.map().site_count();
    s.units[1].heading = 0.;
    assert!(order(&mut s, id, Action::DigIn));
    advance(&mut s, 10 * HZ);
    assert!(order(&mut s, id, Action::Stop));
    advance(&mut s, 30 * HZ);
    assert_eq!(s.buildings.len(), b);
    assert!(order(&mut s, id, Action::DigIn));
    assert!(!s.command(0, &[id], Action::Move(pos), true));
    advance(&mut s, 30 * HZ);
    let site = s.building(b).unwrap();
    assert!(site.defensive && !site.heavy);
    assert_eq!(site.size, [8., 4.]);
    assert_eq!(site.max_hp, 126.);
    assert_eq!(site.capacity, 2);
    assert_eq!(s.building_at([pos[0], pos[1] + 3.5]), Some(b));
    assert_ne!(s.building_at([pos[0] + 3.5, pos[1]]), Some(b));
    assert!(order(&mut s, id, Action::Ungarrison));
    advance(&mut s, 2 * HZ - 1);
    assert_eq!(s.units[1].building, Some(b));
    s.step();
    assert!(s.units[1].building.is_none() && !s.units[1].dug_in);
    assert!(s.map().walkable(s.units[1].pos) && !site.contains(s.units[1].pos));
    assert_eq!(s.building_at(pos), Some(b));
    let mut second = s.units[1].clone();
    second.id = s.next_id;
    s.next_id += 1;
    s.units.push(second);
    assert!(s.command(0, &[id, s.next_id - 1], Action::Garrison(b), false));
    advance(&mut s, 3 * HZ);
    assert!(
        s.units[1..]
            .iter()
            .all(|u| u.building == Some(b) && u.dug_in)
    );
    let mut third = s.units[1].clone();
    third.id = s.next_id;
    third.building = None;
    third.dug_in = false;
    s.next_id += 1;
    s.units.push(third);
    let last = s.units.last().unwrap().id;
    assert!(!order(&mut s, last, Action::Garrison(b)));
    s.buildings[b] = 1.;
    assert!(order(&mut s, carrier, Action::AttackBuilding(b)));
    advance(&mut s, 20 * HZ);
    assert_eq!(s.buildings[b], 0.);
    assert_ne!(s.building_at(pos), Some(b));
    assert!(s.units.iter().all(|u| u.building.is_none() && !u.dug_in));
    assert!(!order(&mut s, id, Action::Garrison(b)));
    s.apply(0, Order::Forfeit);
    s.apply(0, Order::Rematch);
    s.apply(1, Order::Rematch);
    assert!(s.defenses.is_empty());
    assert_eq!(s.buildings.len(), b);
}

#[test]
fn tagged_heavy_squads_have_slower_entry_and_single_occupancy() {
    let mut s = squad();
    let mut data = s.units[1].data().clone();
    data.weapons[0].tags.push("heavy".into());
    assert_eq!(data.entry_ticks(), 5 * HZ);
    let b = s.buildings.len();
    let site = Defense {
        pos: s.units[0].pos,
        heading: 0.,
        heavy: data.heavy_squad(),
    };
    s.defenses.push(site);
    s.buildings.push(site.max_hp());
    let site = s.building(b).unwrap();
    assert_eq!(site.capacity, 1);
    assert_eq!(site.size, [6., 6.]);
    assert_eq!(site.max_hp, 127.);
}

#[test]
fn private_human_slots_vote_control_and_redeploy_on_the_other_side() {
    let mut s = State::default();
    let decks = &catalog().starters;
    assert!(s.add_cpu(1, decks[6].clone(), 2));
    assert!(s.add_guest(0, decks[3].clone()));
    assert!(s.add_guest(1, decks[7].clone()));
    assert_eq!(s.human_seats(), vec![0, 1, 3, 4]);
    assert!(!s.apply(2, Order::Ready));
    assert!(!s.apply(usize::MAX, Order::Ready));
    assert_eq!(s.for_seat(2), State::default());
    assert_eq!(s.for_seat(usize::MAX), State::default());
    assert!(!s.apply(
        3,
        Order::Setup {
            map: 2,
            difficulty: 0
        }
    ));
    assert!(s.apply(3, Order::Deck(decks[2].clone())));
    assert!(s.apply(3, Order::Starter));
    assert!(s.apply(3, Order::ResetPlan));
    let p = s.map().entries[0][0];
    assert!(s.apply(0, Order::Buy { card: 0, pos: p }));
    assert!(s.apply(3, Order::Buy { card: 0, pos: p }));
    let mine = s.units.iter().find(|u| u.owner == 3).unwrap().id;
    let ally = s.units.iter().find(|u| u.owner == 0).unwrap().id;
    let command = |id| Order::Command {
        ids: vec![id],
        action: Action::Move(p),
        queue: false,
    };
    assert!(!s.apply(3, command(ally)));
    assert!(!s.apply(0, command(mine)));
    assert!(s.apply(3, command(mine)));
    assert!(s.apply(3, Order::Ready));
    assert!(!s.apply(3, Order::ResetPlan));
    assert!(!s.apply(
        0,
        Order::Setup {
            map: 2,
            difficulty: 0
        }
    ));
    assert!(!s.add_guest(0, decks[0].clone()));
    let view = s.for_seat(3);
    assert!(view.ready[1]);
    assert_eq!(view.team(1), 0);
    assert_eq!(view.decks[0], decks[2]);
    assert_eq!(view.credits[0], s.cpu[1].credits);
    assert_eq!(view.remaining[0], s.cpu[1].remaining);
    assert_eq!(view.units[view.index(mine).unwrap()].owner, 0);
    assert_eq!(view.units[view.index(ally).unwrap()].owner, 3);
    assert!(s.apply(0, Order::Ready));
    assert!(s.apply(1, Order::Ready));
    assert_eq!(s.phase, Phase::Lobby);
    assert!(s.apply(4, Order::Ready));
    assert_eq!(s.phase, Phase::Playing);
    let dest = s.map().zones[0].pos;
    assert!(s.apply(3, Order::Buy { card: 1, pos: dest }));
    let guest = s.for_seat(3);
    assert_eq!(guest.deliveries[0].owner, 0);
    assert_eq!(guest.deliveries[0].movement, Travel::Fast);
    assert!(s.for_seat(0).deliveries.is_empty());
    let before = s.cpu[1].credits;
    s.step();
    assert_eq!(s.cpu[1].credits, before);
    assert!(s.apply(3, Order::Forfeit));
    assert_eq!(s.winner, Some(1));
    for seat in [0, 1, 4] {
        assert!(s.apply(seat, Order::Rematch));
    }
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.apply(3, Order::Rematch));
    assert_eq!(s.phase, Phase::Lobby);
    assert_eq!(s.team(3), 1);
    assert_eq!(s.for_seat(3).team(1), 1);
    assert_eq!(s.for_seat(3).decks[1], decks[2]);
    assert_eq!(s.cpu[1].credits, START_CREDITS);
    assert_eq!(s.human_seats(), vec![0, 1, 3, 4]);
    assert!(s.units.iter().all(|u| u.owner == 2));
}
#[test]
fn all_ten_humans_deploy_and_vote_independently() {
    let mut s = State::default();
    for i in 0..8 {
        assert!(s.add_guest(i % 2, catalog().starters[i].clone()));
    }
    assert!(!s.add_guest(1, catalog().starters[0].clone()));
    assert_eq!(s.human_seats().len(), 10);
    for seat in s.human_seats() {
        assert!(s.apply(seat, Order::Starter), "seat {seat}");
        assert!(s.apply(seat, Order::Ready));
    }
    assert_eq!(s.phase, Phase::Playing);
    assert!(s.cpu.iter().all(|c| c.human && c.ready && c.credits < 500));
    s.step();
    assert!(s.deliveries.is_empty());
    assert!(s.units.iter().all(|u| u.orders.is_empty()));
    s.tick = s.regulation() - 1;
    s.step();
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.cpu.iter().all(|c| !c.ready));
}

#[test]
fn a_squad_walks_to_the_landmark_door_and_leaves_on_the_street() {
    let mut s = squad();
    let (carrier, passenger) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    let site = s.map().buildings[0].pos;
    let p = s.map().nearby_ground(site).unwrap();
    let start = [p[0] + (p[0] - site[0]) * 0.5, p[1] + (p[1] - site[1]) * 0.5];
    s.units[1].pos = start;
    assert!(order(&mut s, passenger, Action::Garrison(0)));
    assert_eq!(s.units[1].path.last(), Some(&p));
    advance(&mut s, 15 * HZ);
    assert_eq!(s.units[1].building, Some(0));
    assert!(order(&mut s, passenger, Action::Ungarrison));
    advance(&mut s, 4 * HZ);
    assert!(s.map().walkable(s.units[1].pos));
    assert!(distance(s.units[1].pos, site) < 80.);
}

fn kind(id: &str) -> usize {
    catalog().units.iter().position(|u| u.id == id).unwrap()
}

#[test]
fn regular_units_cannot_capture_a_flag() {
    let mut s = playing();
    s.units.push(Unit {
        id: 1,
        kind: kind("sdf_trooper"),
        pos: s.map().zones[0].pos,
        hp: 10.,
        morale: 100.,
        ..Default::default()
    });
    advance(&mut s, SCORE_TICKS);
    assert_eq!(s.zones[0], Control::default());
    assert_eq!(s.scores, [0; 2]);
}

#[test]
fn aircraft_cruise_at_the_listed_kmh_at_every_rank() {
    let map = maps::get(0);
    for (kind, data) in catalog()
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.can_fly())
    {
        for veterancy in 0..=2 {
            let start = [-9000., 0.];
            let mut aircraft = Unit {
                kind,
                veterancy,
                pos: start,
                drive_speed: data.road_mps(),
                path: vec![[9900., 0.]],
                ..Default::default()
            };
            for _ in 0..36 * HZ {
                aircraft.move_tick(map, false);
            }
            // 36 seconds is one hundredth of an hour.
            let metres = distance(start, aircraft.pos);
            assert!(
                (metres - data.road * 10.).abs() < 0.01,
                "{} at rank {veterancy} flew {metres} m",
                data.id
            );
        }
    }
}

#[test]
fn a_plane_reverses_course_by_flying_a_bank() {
    let mut s = with_fighter();
    let u = &mut s.units[0];
    u.heading = 0.;
    u.veterancy = 2;
    let speed = u.data().road_mps();
    let id = u.id;
    let goal = [-3000., 0.];
    assert!(order(&mut s, id, Action::Move(goal)));
    for _ in 0..HZ {
        let start = s.units[0].pos;
        let heading = s.units[0].heading;
        s.step();
        let u = &s.units[0];
        let forward =
            (u.pos[0] - start[0]) * u.heading.cos() + (u.pos[1] - start[1]) * u.heading.sin();
        assert!(
            (forward - speed * STEP).abs() < 0.01,
            "flew {forward} m forward"
        );
        assert!((u.heading - heading).abs() <= PI / 4. * STEP + 1e-5);
    }
    assert!((s.units[0].heading.abs() - PI / 4.).abs() < 0.001);
    assert!(s.units[0].pos[0] > 0.);
    assert!(s.units[0].pos[1].abs() > speed * 0.3);
}

#[test]
fn planes_finish_nearby_waypoints_inside_the_turn_circle() {
    for goal in [[0., 100.], [50., -50.], [-100., 0.], [0., 0.]] {
        let mut s = with_fighter();
        let id = s.units[0].id;
        assert!(order(&mut s, id, Action::Move(goal)));
        for _ in 0..12 * HZ {
            s.step();
            if s.units[0].orders.is_empty() {
                break;
            }
        }
        let u = &s.units[0];
        assert!(u.orders.is_empty(), "{goal:?} missed at {:?}", u.pos);
        assert!(distance(u.pos, goal) <= 2. * u.data().road_mps() * STEP);
    }
}

#[test]
fn planes_bank_before_the_edge_and_keep_flying_after_arrival() {
    let mut s = with_fighter();
    let edge = s.map().size * 0.5;
    for goal in [[edge, 0.], [edge, edge], [-edge, edge]] {
        let id = s.units[0].id;
        assert!(order(&mut s, id, Action::Move(goal)));
        for _ in 0..70 * HZ {
            let heading = s.units[0].heading;
            s.step();
            let u = &s.units[0];
            assert!((u.heading - heading).abs() <= PI / 4. * STEP + 1e-5);
            assert!(u.pos.iter().all(|v| v.abs() <= edge), "{:?}", u.pos);
        }
        assert!(s.units[0].orders.is_empty(), "{goal:?}");
    }
}

#[test]
fn planes_keep_flying_at_stop_arrival_and_the_map_edge_while_helicopters_hover() {
    let mut s = playing();
    let edge = s.map().size * 0.5;
    for (id, name) in [(1, "sdf_nova_fighter_asf"), (2, "sdf_falcon_gunship_at")] {
        s.units.push(Unit {
            id,
            kind: kind(name),
            pos: [edge, edge],
            heading: -3. * PI / 4.,
            hp: 10.,
            ammo: catalog().units[kind(name)]
                .weapons
                .iter()
                .map(|w| w.ammo)
                .collect(),
            morale: 100.,
            ..Default::default()
        });
    }
    let minimum = s.units[0].data().field_mps() * 0.5 * STEP;
    for tick in 0..20 * HZ {
        let start = s.units[0].pos;
        if tick == 1 {
            assert!(order(&mut s, 1, Action::Move(start)));
        }
        if tick == 2 {
            assert!(order(&mut s, 1, Action::Stop));
        }
        s.step();
        let end = s.units[0].pos;
        assert!(
            distance(start, end) >= minimum - 0.01,
            "{tick} {start:?} {end:?}"
        );
        assert!(end.iter().all(|v| v.abs() <= edge));
        assert_eq!(s.units[1].pos, [edge, edge]);
    }
}

#[test]
fn a_cpu_command_squad_dismounts_to_capture_and_boards_for_the_next_flag() {
    let mut s = State::default();
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].commander)
        .unwrap();
    assert!(s.apply(
        0,
        Order::Buy {
            card,
            pos: s.map().entries[0][1]
        }
    ));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Ready));
    }
    for unit in &mut s.units {
        unit.pos = maps::get(0).zones[0].pos;
    }
    advance(&mut s, 3 * HZ);
    assert_eq!(s.zones[0].owner, None);
    for _ in 0..20 * HZ {
        s.bot(0);
        s.step();
    }
    assert_eq!(s.zones[0].owner, Some(0));
    assert_eq!(s.units[1].mounted, Some(s.units[0].id));
    assert!(matches!(s.units[0].orders.first(), Some(Action::Fast(_))));
}

fn bombing_run(bomber: &str, goal: Point) -> State {
    let mut s = playing();
    let kind = kind(bomber);
    let data = &catalog().units[kind];
    s.units.push(Unit {
        id: 1,
        kind,
        air_slot: Some(0),
        hp: data.hp,
        morale: 100.,
        ammo: data.weapons.iter().map(|w| w.ammo).collect(),
        timers: vec![0.; data.weapons.len()],
        ..Default::default()
    });
    assert!(order(&mut s, 1, Action::AttackGround(goal)));
    s
}

#[test]
fn a_plane_cannot_shoot_behind_it_and_banks_for_another_pass() {
    let goal = [-600., 0.];
    let mut s = bombing_run("sdf_nova_fighter_bomber", goal);
    let mut passes = 0;
    let mut fired = false;
    for _ in 0..30 * HZ {
        let u = &s.units[0];
        let ahead = (goal[0] - u.pos[0]) * u.heading.cos() + (goal[1] - u.pos[1]) * u.heading.sin();
        let side = (goal[1] - u.pos[1]) * u.heading.cos() - (goal[0] - u.pos[0]) * u.heading.sin();
        if ahead <= 0. {
            fired = false;
        }
        s.step();
        let u = &s.units[0];
        if u.shot == Some((s.tick, goal)) {
            assert!(ahead > side.abs(), "shot outside arc at tick {}", s.tick);
            if !fired {
                passes += 1;
                fired = true;
            }
            if passes == 2 {
                return;
            }
        }
    }
    panic!("only {passes} firing passes");
}

#[test]
fn a_plane_on_a_fast_route_cannot_drop_bombs_behind_its_gun_target() {
    let mut s = aa_match(
        "sdf_nova_fighter_bomber",
        "vanguard_raven_hunter",
        [650., 0.],
    );
    s.units[0].air_slot = Some(0);
    s.units[1].ammo.fill(0);
    s.units[1].hp = 10000.;
    let mut rear = aa_match(
        "sdf_nova_fighter_bomber",
        "vanguard_command_squad",
        [-100., 0.],
    )
    .units
    .remove(1);
    rear.id = 3;
    s.units.push(rear);
    let ammo = s.units[0].ammo.clone();
    let route = Action::Fast([2500., 0.]);
    assert!(order(&mut s, 1, route));
    advance(&mut s, HZ);
    let u = &s.units[0];
    assert!(u.ammo[0] < ammo[0]);
    assert_eq!(u.ammo[1], ammo[1]);
    assert_eq!(u.weapons[1].target, None);
    assert_eq!(u.orders, [route]);
    assert_eq!(u.heading, 0.);
}

#[test]
fn a_plane_can_aim_on_approach_but_only_drop_short_range_bombs_in_range() {
    let goal = [800., 0.];
    let mut s = bombing_run("vanguard_titan_bomber", goal);
    for _ in 0..8 * HZ {
        let remaining = goal[0] - s.units[0].pos[0];
        s.step();
        if s.units[0].shot.is_some() {
            assert!(remaining > 0. && remaining <= 100.);
            return;
        }
    }
    panic!("missed the entire bombing window");
}

#[test]
fn a_plane_keeps_a_visible_contact_while_banking_outside_bomb_range() {
    let mut s = aa_match("vanguard_titan_bomber", "sdf_command_squad", [50., 0.]);
    s.units[0].air_slot = Some(0);
    s.units[1].ammo.fill(0);
    let route = Action::Move([2000., 0.]);
    assert!(order(&mut s, 1, route));
    for _ in 0..15 * HZ {
        let before = s.units[0].clone();
        s.step();
        let u = &s.units[0];
        assert_eq!(u.orders, [route]);
        if let Some((_, pos)) = u.shot {
            assert!(before.in_firing_arc(pos));
            assert!(distance(before.pos, pos) <= 100.);
            return;
        }
        assert_eq!(u.target, Some(2), "lost contact at tick {}", s.tick);
    }
    panic!("never came around to bomb the target");
}

#[test]
fn a_plane_finishes_a_queued_strike_when_it_flies_past_mid_burst() {
    let goal = [140., 0.];
    let mut s = bombing_run("sdf_nova_fighter_bomber", goal);
    let next = Action::Move([2000., 0.]);
    assert!(s.apply(
        0,
        Order::Command {
            ids: vec![1],
            action: next,
            queue: true
        }
    ));
    advance(&mut s, HZ);
    assert!(s.units[0].shot.is_some());
    assert_eq!(s.units[0].orders, [next]);
}

#[test]
fn aiming_and_firing_do_not_freeze_a_plane() {
    let mut s = playing();
    for (i, name) in ["sdf_nova_fighter_asf", "vanguard_raven_hunter"]
        .into_iter()
        .enumerate()
    {
        let kind = kind(name);
        let data = &catalog().units[kind];
        s.units.push(Unit {
            kind,
            id: i as u32 + 1,
            team: i,
            pos: [500. * i as f32, 0.],
            hp: data.hp,
            morale: 100.,
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; data.weapons.len()],
            return_fire: i == 1,
            ..Default::default()
        });
    }
    s.units[1].ammo.fill(0); // Keep the helicopter's penetrable rear facing the fighter.
    assert!(order(&mut s, 1, Action::Attack(2)));
    for _ in 0..5 * HZ {
        let p = s.units[0].pos;
        s.step();
        assert!(distance(p, s.units[0].pos) >= 0.5 * s.units[0].data().field_mps() * STEP - 0.01);
        if s.units[0].shot.is_some() {
            return;
        }
    }
    panic!("plane never fired");
}

fn aa_match(defender: &str, target: &str, offset: Point) -> State {
    let mut s = playing();
    for (team, name) in [defender, target].into_iter().enumerate() {
        let kind = kind(name);
        let data = &catalog().units[kind];
        s.units.push(Unit {
            kind,
            id: team as u32 + 1,
            team,
            pos: if team == 0 { [0., 0.] } else { offset },
            hp: data.hp,
            morale: 100.,
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; data.weapons.len()],
            return_fire: team == 1,
            ..Default::default()
        });
    }
    s
}

// A firing lane across a blocked street on Black Isle. A friendly observer
// on the far side can see the target even when the gun cannot.
fn spotted_across_a_street(shooter: &str) -> State {
    spotted_pair(shooter, [-10945., -17280.], [-10655., -17280.])
}

fn spotted_pair(shooter: &str, source: Point, target: Point) -> State {
    let source = source.map(|x| x * 4. / 9.);
    let target = target.map(|x| x * 4. / 9.);
    let mut s = aa_match(shooter, "vanguard_hunter_tank", target);
    s.units[0].pos = source;
    s.units[1].owner = 1;
    let mut observer = s.units[0].clone();
    observer.id = 3;
    observer.pos = [target[0] + 5., target[1]];
    observer.return_fire = true;
    s.units.push(observer);
    assert!(s.visible(&s.units[1]));
    assert!(!s.clear_sight(s.units[0].pos, target));
    assert!(s.units[0].can_reach(s.units[1].target_class(), distance(s.units[0].pos, target)));
    assert!(order(&mut s, 1, Action::Attack(2)));
    s
}

#[test]
fn obstructed_attack_does_not_stall_the_queued_move() {
    let mut s = spotted_across_a_street("sdf_bastion_mbt");
    let dest = s.map().zones[0].pos;
    assert!(s.command(0, &[1], Action::Move(dest), true));
    let mut clear = s.clone();
    clear.units[0].pos = clear.units[2].pos;
    advance(&mut clear, 10 * HZ);
    assert!(clear.units[0].shot.is_some());
    let start = s.units[0].pos;
    advance(&mut s, 3 * HZ);
    assert_eq!(s.units[0].orders, [Action::Attack(2), Action::Move(dest)]);
    assert_eq!(s.units[0].pos, start);
    assert!(s.units[0].shot.is_none());
    s.step();
    assert_eq!(s.units[0].orders, [Action::Move(dest)]);
    // The tank must first bring its nose round to the resumed route.
    let turn_ticks = half_turn_ticks(&s.units[0]);
    advance(&mut s, turn_ticks + HZ);
    assert_ne!(s.units[0].pos, start);
}

#[test]
fn blocked_direct_fire_cancels_a_stale_chase_and_restarts_aim() {
    let mut s = spotted_across_a_street("sdf_bastion_mbt");
    let from = s.units[0].pos;
    let enemy = s.units[1].pos;
    // The unit had been chasing a distant target when it entered range.
    s.units[0].path = vec![enemy];
    s.units[0].aim = HZ;
    s.step();
    assert_eq!(s.units[0].aim, 0);
    assert!(s.units[0].shot.is_none());
    assert!(!s.units[0].path.contains(&enemy));
    assert!(distance(s.units[0].pos, enemy) >= distance(from, enemy));
    assert_eq!(s.units[0].orders, [Action::Attack(2)]);
}

fn spotted_near_a_corner() -> State {
    // The tank starts screened, with a clear lane one four-metre sidestep away.
    let s = spotted_pair("sdf_bastion_mbt", [-10870., -17443.], [-10730., -17443.]);
    let [x, y] = s.units[0].pos;
    assert!(s.clear_sight([x, y + 4.], s.units[1].pos));
    s
}

#[test]
fn blocked_side_step_finds_a_lane() {
    let mut s = spotted_near_a_corner();
    // Test the firing lane without a return shot killing the stepping tank.
    s.units[1].ammo.clear();
    let from = s.units[0].pos;
    let enemy = s.units[1].pos;
    assert!(s.attack_blocked(&s.units[0], 2));
    s.step();
    let lane = s.units[0].path[0];
    assert_eq!(lane, [from[0], from[1] + 4.]);
    assert!(s.map().segment_open(from, lane));
    assert!(s.clear_sight(lane, enemy));
    advance(&mut s, 7 * HZ);
    let tank = &s.units[0];
    // The first few centimetres of travel finish the turn into the lane.
    assert!((tank.pos[0] - from[0]).abs() < 0.1);
    assert!(distance(tank.pos, from) <= 4.);
    assert!(s.clear_sight(tank.pos, enemy));
    assert!(tank.shot.is_some());
}

#[test]
fn blocked_shot_does_not_chase_a_target_that_leaves_range() {
    let mut s = spotted_near_a_corner();
    let dest = s.map().zones[0].pos;
    assert!(s.command(0, &[1], Action::Move(dest), true));
    s.step();
    let p = s.units[0].pos;
    assert!(!s.units[0].path.is_empty());
    let far = s.map().entries[1][0];
    s.units[1].pos = far;
    s.units[2].pos = far;
    assert!(s.visible(&s.units[1]));
    s.step();
    assert_eq!(s.units[0].pos, p);
    assert_eq!(s.units[0].orders, [Action::Move(dest)]);
}

#[test]
fn blocked_moving_target_reacquires_and_hidden_contact_drops_the_side_step() {
    let mut s = spotted_near_a_corner();
    let dest = s.map().zones[0].pos;
    assert!(s.command(0, &[1], Action::Move(dest), true));
    assert!(s.for_seat(0).attack_blocked(&s.units[0], 2));
    s.step();
    let p = s.units[0].pos;
    let mut lost = s.clone();
    lost.units[1].pos = lost.map().entries[1][0];
    let view = lost.for_seat(0);
    assert!(!view.attack_blocked(&view.units[0], 2));
    assert_eq!(view.units[0].orders, [Action::Move(dest)]);
    assert!(view.units[0].path.is_empty());
    lost.step();
    assert_eq!(lost.units[0].pos, p);
    assert_eq!(lost.units[0].orders, [Action::Move(dest)]);
    assert_eq!(lost.units[0].path.last(), Some(&dest));
    s.units[1].pos = [p[0] - 5., p[1]];
    assert!(!s.attack_blocked(&s.units[0], 2));
    s.step();
    assert_eq!(s.units[0].pos, p);
    assert!(s.units[0].path.is_empty());
    assert_eq!(s.units[0].aim, 1);
}

#[test]
fn garrison_rejects_impossible_attacks_but_can_queue_one_after_exiting() {
    let mut s = aa_match("sdf_trooper", "vanguard_hunter_tank", [8100., 0.]);
    s.units[0].pos = [-8100., 0.];
    s.units[1].owner = 1;
    let mut scout = s.units[0].clone();
    scout.id = 3;
    scout.pos = [8105., 0.];
    scout.return_fire = true;
    s.units.push(scout);
    s.dig_in(0);
    assert!(s.visible(&s.units[1]));
    assert!(order(&mut s, 1, Action::Ungarrison));
    s.step();
    let mut close = s.clone();
    close.units[1].pos = [-8104., 0.];
    assert!(order(&mut close, 1, Action::Attack(2)));
    assert_eq!(close.units[0].orders, [Action::Attack(2)]);
    let mut queued = s.clone();
    assert!(queued.command(0, &[1], Action::Attack(2), true));
    assert_eq!(
        queued.units[0].orders,
        [Action::Ungarrison, Action::Attack(2)]
    );
    let before = s.units[0].clone();
    assert!(!order(&mut s, 1, Action::Attack(2)));
    assert_eq!(s.units[0], before);
    assert!(!order(&mut s, 1, Action::AttackBuilding(0)));
    assert_eq!(s.units[0], before);
    advance(&mut s, 3 * HZ);
    assert!(s.units[0].building.is_none());
    advance(&mut queued, 3 * HZ);
    assert!(queued.units[0].building.is_none());
    assert_eq!(queued.units[0].orders, [Action::Attack(2)]);
    assert!(!queued.units[0].path.is_empty());
}

#[test]
fn blocked_garrison_cannot_replace_an_exit_with_a_shot_through_cover() {
    let mut s = spotted_across_a_street("sdf_trooper");
    s.dig_in(0);
    assert!(order(&mut s, 1, Action::Ungarrison));
    s.step();
    assert!(!order(&mut s, 1, Action::Attack(2)));
    assert_eq!(s.units[0].orders, [Action::Ungarrison]);
    assert_eq!(s.units[0].elapsed, 1);
}

#[test]
fn blocked_garrison_holds_cover_then_drops_an_impossible_attack() {
    let mut s = spotted_across_a_street("sdf_trooper");
    s.dig_in(0);
    let pos = s.units[0].pos;
    let building = s.units[0].building;
    advance(&mut s, 3 * HZ);
    assert_eq!(s.units[0].orders, [Action::Attack(2)]);
    s.step();
    assert_eq!(s.units[0].building, building);
    assert_eq!(s.units[0].pos, pos);
    assert!(s.units[0].shot.is_none() && s.units[0].orders.is_empty());
}

#[test]
fn blocked_ground_sight_does_not_interrupt_indirect_fire() {
    let mut s = spotted_pair(
        "sdf_barrage_launcher",
        [-17200., -17280.],
        [-10655., -17280.],
    );
    let start = s.units[0].pos;
    assert!(!s.attack_blocked(&s.units[0], 2));
    advance(&mut s, 8 * HZ);
    assert!(s.units[0].shot.is_some());
    assert_eq!(s.units[0].pos, start);
}

#[test]
fn a_plane_takes_no_damage_until_the_missile_reaches_it() {
    let mut s = aa_match("sdf_horizon", "vanguard_star_fighter", [2300., 0.]);
    s.enable_combat_feedback();
    s.rng = 0;
    s.units[1].hp = 0.01;
    s.units[1].flares_spent = true;
    for _ in 0..2 * HZ {
        // The fighter is already flying at launch, so the gun can lead it.
        s.step();
        if s.units[0].shot.is_some() {
            break;
        }
    }
    assert!(s.units[0].shot.is_some());
    assert_eq!(s.units[1].hp, 0.01, "missile just left the launcher");
    assert_eq!(s.units[1].morale, 100.);
    let launch = s.for_seat(0).combat.pop().unwrap();
    assert!(launch.impact.is_none());
    let ShotStage::Flying {
        aim,
        target: Some(target),
        landing,
    } = launch.source.unwrap().stage
    else {
        panic!("expected a visible missile");
    };
    assert_eq!(landing, s.tick + 54);
    assert!(aim[0] > target.pos[0] + 400.);
    s.units.remove(0);
    advance(&mut s, 53);
    assert_eq!(s.units[0].hp, 0.01);
    assert_eq!(s.kills, [0, 0]);
    s.step();
    assert!(s.units.is_empty());
    assert_eq!(s.kills, [1, 0]);
    let hit = s.for_seat(1).combat.pop().unwrap();
    assert_eq!(hit.tick, landing);
    let impact = hit.impact.unwrap();
    assert_ne!(
        impact.pos, target.pos,
        "the aircraft moved during the flight"
    );
    assert_eq!(impact.pos, impact.unit.unwrap().pos);
    assert_eq!(impact.outcome, Outcome::Destroyed);
}

fn fighter_under_missile_fire() -> State {
    let mut launch = aa_match("sdf_horizon", "vanguard_star_fighter", [1000., 0.]);
    launch.units[1].owner = 1;
    launch.rng = 0;
    for (queue, dest) in [(false, [6000., 0.]), (true, [7500., 1000.])] {
        assert!(launch.apply(
            1,
            Order::Command {
                ids: vec![2],
                action: Action::Fast(dest),
                queue,
            }
        ));
    }
    for _ in 0..2 * HZ {
        launch.step();
        if !launch.pending_shots.is_empty() {
            break;
        }
    }
    // Incoming fire remains a threat even when the launcher disappears.
    launch.units.remove(0);
    launch
}

fn helicopter_under_missile_fire(name: &str) -> State {
    let mut launch = aa_match("sdf_sunflare", name, [1000., 0.]);
    launch.units[1].owner = 1;
    launch.units[1].timers.fill(10.);
    for _ in 0..3 * HZ {
        launch.step();
        if !launch.pending_shots.is_empty() {
            break;
        }
    }
    assert_eq!(launch.pending_shots.len(), 1);
    launch.units.remove(0);
    launch
}

#[test]
fn manual_flares_are_immediate_and_do_not_change_the_flight_plan() {
    for mut s in [
        fighter_under_missile_fire(),
        helicopter_under_missile_fire("vanguard_raven_hunter"),
    ] {
        let id = s.units[0].id;
        s.enable_combat_feedback();
        assert!(!s.command(1, &[id], Action::Flares, false));
        assert!(s.command(1, &[id], Action::AutoEvade(false), false));
        assert!(!s.command(0, &[id], Action::Flares, false));
        let mut clear = s.clone();
        clear.pending_shots.clear();
        assert!(s.command(1, &[id], Action::Flares, true));
        assert!(s.units[0].flares_spent);
        assert!(!s.command(1, &[id], Action::Flares, false));
        let view = s.for_seat(1);
        assert_eq!(view.flares.len(), 1);
        assert_eq!(view.flares[0].tick, s.tick);
        assert_eq!(s.units[0].orders, clear.units[0].orders);
        advance(&mut clear, HZ / 3);
        advance(&mut s, HZ / 3);
        assert_eq!(s.units[0].pos, clear.units[0].pos);
        assert_eq!(s.units[0].heading, clear.units[0].heading);
    }
}

#[test]
fn manual_flares_can_decoy_a_just_launched_missile_but_can_also_fail() {
    for (seed, hit) in [(0, false), (1, true)] {
        let mut s = fighter_under_missile_fire();
        let hp = s.units[0].hp;
        let landing = s.pending_shots[0].landing;
        s.rng = seed;
        assert!(s.command(1, &[2], Action::AutoEvade(false), false));
        assert!(s.command(1, &[2], Action::Flares, false));
        while s.tick < landing {
            s.step();
        }
        assert_eq!(s.units.first().is_none_or(|u| u.hp < hp), hit);
    }
}

#[test]
fn auto_evade_switch_controls_both_dodging_and_flare_release() {
    for mut s in [
        fighter_under_missile_fire(),
        helicopter_under_missile_fire("vanguard_raven_hunter"),
    ] {
        let id = s.units[0].id;
        let orders = s.units[0].orders.clone();
        let mut clear = s.clone();
        clear.pending_shots.clear();
        assert!(!s.units[0].auto_evade_disabled);
        assert!(s.command(1, &[id], Action::AutoEvade(false), true));
        advance(&mut clear, HZ / 3);
        advance(&mut s, HZ / 3);
        assert_eq!(s.units[0].pos, clear.units[0].pos);
        assert_eq!(s.units[0].heading, clear.units[0].heading);
        assert!(!s.units[0].flares_spent);
        assert_eq!(s.units[0].orders, orders);
        assert!(s.command(1, &[id], Action::AutoEvade(true), false));
        s.step();
        clear.step();
        assert!(s.units[0].flares_spent);
        assert_ne!(s.units[0].pos, clear.units[0].pos);
        assert_eq!(s.units[0].orders, orders);
        assert!(s.command(1, &[id], Action::AutoEvade(false), false));
        assert!(
            s.units[0]
                .missile_warning(&s.pending_shots, s.tick + 1)
                .is_none()
        );
        assert!(s.units[0].flares_spent);
    }
}

#[test]
fn hovering_helicopters_dodge_by_rank_then_return_to_station() {
    let launch = helicopter_under_missile_fire("vanguard_raven_hunter");
    let landing = launch.pending_shots[0].landing;
    let station = launch.units[0].pos;
    for (rank, delay) in [(0, 18), (1, 12), (2, 6)] {
        let mut s = launch.clone();
        s.units[0].veterancy = rank;
        advance(&mut s, delay - 1);
        assert_eq!(s.units[0].pos, station);
        s.step();
        let step = s.units[0].data().road_mps() * STEP;
        assert!((distance(station, s.units[0].pos) - step).abs() < 0.001);
        while s.tick < landing {
            s.step();
        }
        assert!((s.units[0].pos[1] - station[1]).abs() > 20.);
        assert!(s.units[0].orders.is_empty());
        assert_eq!(s.units[0].hp, launch.units[0].hp);
        assert_eq!(s.units[0].hover_station, Some(station));
        assert_eq!(s.for_seat(1).units[0].hover_station, None);
        advance(&mut s, HZ);
        assert_eq!(s.units[0].pos, station);
        assert!(s.units[0].orders.is_empty());
    }
}

#[test]
fn helicopters_resume_queued_waypoints_and_respect_redirects_during_a_dodge() {
    let launch = helicopter_under_missile_fire("vanguard_raven_hunter");
    let landing = launch.pending_shots[0].landing;
    let first = [1120., 0.];
    let last = [1120., -150.];
    for redirect in [false, true] {
        let mut s = launch.clone();
        if redirect {
            advance(&mut s, 22);
            assert!(s.units[0].hover_station.is_some());
        }
        for (queue, dest) in [(false, first), (true, last)] {
            assert!(s.command(1, &[2], Action::Fast(dest), queue));
        }
        while s.tick < landing {
            s.step();
        }
        assert_eq!(s.units[0].orders, [Action::Fast(first), Action::Fast(last)]);
        assert_eq!(s.units[0].path, [first]);
        let from = s.units[0].pos;
        assert!(from[1].abs() > 20.);
        s.step();
        assert!(distance(s.units[0].pos, first) < distance(from, first));
        advance(&mut s, 14 * HZ);
        assert_eq!(s.units[0].pos, last);
        assert!(s.units[0].orders.is_empty());
    }
}

#[test]
fn a_descending_command_helicopter_dodges_before_finishing_its_landing() {
    let mut s = helicopter_under_missile_fire("vanguard_command_lift");
    s.units[0].flares_spent = true;
    s.rng = 43;
    let station = s.units[0].pos;
    assert!(s.units[0].landing_ticks > 0 && s.units[0].airborne());
    advance(&mut s, 17);
    let descent = s.units[0].landing_ticks;
    s.step();
    assert_ne!(s.units[0].pos, station);
    assert_eq!(s.units[0].landing_ticks, descent - 1);
    advance(&mut s, 3 * HZ);
    assert_eq!(s.units[0].pos, station);
    assert!(s.units[0].landed());
}

#[test]
fn a_command_helicopter_on_the_ground_does_not_dodge_or_abandon_its_flag() {
    let mut s = helicopter_under_missile_fire("vanguard_command_lift");
    let flag = s.map().zones[0].pos;
    s.units[0].pos = flag;
    s.units[0].landing_ticks = LANDING_TICKS;
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, flag);
    assert!(s.units[0].landed());
    assert!(!s.units[0].flares_spent);
    assert_eq!(s.zones[0].capturing, Some(1));
    assert!(s.command(1, &[2], Action::AutoEvade(false), false));
    assert!(!s.command(1, &[2], Action::Flares, false));
}

#[test]
fn a_successful_flare_decoys_a_missile_that_would_hit_a_trained_pilot() {
    let mut s = fighter_under_missile_fire();
    let hp = s.units[0].hp;
    let landing = s.pending_shots[0].landing;
    while s.tick < landing {
        s.step();
    }
    assert_eq!(s.units[0].hp, hp);
    assert_eq!(s.units[0].morale, 100.);
    assert!(s.units[0].flares_spent);
}

#[test]
fn a_failed_flare_still_costs_the_only_burst_and_does_not_cancel_the_dodge() {
    let mut s = fighter_under_missile_fire();
    s.enable_combat_feedback();
    s.rng = 1;
    let landing = s.pending_shots[0].landing;
    advance(&mut s, 17);
    assert!(!s.units[0].flares_spent);
    assert!(s.for_seat(1).flares.is_empty());
    s.step();
    assert!(s.for_seat(1).units[0].flares_spent);
    let burst = s.for_seat(1).flares[0];
    assert_eq!(burst.tick, s.tick);
    assert!(s.for_seat(0).flares.is_empty());
    while s.tick + 1 < landing {
        s.step();
    }
    assert!(s.units[0].heading.abs() > 0.4);
    assert!(s.units[0].flares_spent);
    s.step();
    assert_eq!(s.for_seat(1).flares, [burst]);
    assert_eq!(s.kills, [1, 0]);
    advance(&mut s, FlareBurst::DURATION);
    assert!(s.for_seat(1).flares.is_empty());
}

#[test]
fn helicopters_get_one_automatic_burst_and_only_trucks_can_replace_it() {
    let mut s = helicopter_under_missile_fire("vanguard_raven_hunter");
    s.enable_combat_feedback();
    s.units[0].veterancy = 2;
    advance(&mut s, 5);
    assert!(!s.units[0].flares_spent);
    s.step();
    assert!(s.units[0].flares_spent);
    assert_eq!(s.for_seat(1).flares.len(), 1);
    for source in ["support_heli", "support_fob", "support_truck_heavy"] {
        let mut field = tactical_fixture(&[source, "vanguard_raven_hunter"]);
        for u in &mut field.units {
            u.hp = u.data().hp;
        }
        field.units[1].flares_spent = true;
        let stock = field.units[0].supply_points;
        advance(&mut field, SUPPLY_SERVICE_TICKS - 1);
        assert!(field.units[1].flares_spent);
        field.step();
        let truck = source == "support_truck_heavy";
        assert_eq!(field.units[1].flares_spent, !truck);
        assert_eq!(
            stock - field.units[0].supply_points,
            if truck { 10 } else { 0 }
        );
    }
}

#[test]
fn planes_replace_spent_flares_during_airwing_service() {
    let mut s = with_fighter();
    let edge = s.map().size * 0.5;
    let u = &mut s.units[0];
    let id = u.id;
    u.flares_spent = true;
    u.pos[0] = -edge + 1.;
    u.heading = PI;
    assert!(order(&mut s, id, Action::AutoEvade(false)));
    assert!(order(&mut s, id, Action::Evacuate));
    s.step();
    assert_eq!(s.hangar[0].service, Service::Rearm);
    assert_eq!(s.hangar[0].ready, s.tick + SUPPLY_SERVICE_TICKS);
    advance(&mut s, SUPPLY_SERVICE_TICKS);
    assert!(s.apply(0, relaunch(id)));
    while !s.deliveries.is_empty() {
        s.step();
    }
    assert!(!s.units[0].flares_spent);
    assert!(s.units[0].auto_evade_disabled);
}

#[test]
fn pilots_break_automatically_by_rank_and_resume_their_route() {
    let launch = fighter_under_missile_fire();
    let landing = launch.pending_shots[0].landing;
    for (rank, delay) in [(0, 18), (1, 12), (2, 6)] {
        let mut s = launch.clone();
        s.units[0].flares_spent = true; // Isolate steering from seeker diversion.
        s.enable_combat_feedback();
        s.units[0].veterancy = rank;
        advance(&mut s, delay - 1);
        assert_eq!(s.units[0].heading, 0.);
        s.step();
        assert!(
            s.units[0].heading.abs() > 0.01,
            "rank {rank} missed the warning"
        );
        while s.tick < landing {
            s.step();
        }
        let plane = &s.units[0];
        assert!(s.for_seat(1).flares.is_empty());
        // On this pass only the trained pilot reacts too late to clear the seeker.
        assert_eq!(plane.hp < launch.units[0].hp, rank == 0);
        assert_eq!(plane.orders, launch.units[0].orders);
        assert_eq!(plane.path, launch.units[0].path);
        let bank = plane.heading.abs();
        assert!(bank > 0.4);
        s.step();
        assert!(s.units[0].heading.abs() < bank, "turn back to the route");
    }
}

#[test]
fn a_new_destination_during_evasion_replaces_the_old_route() {
    let mut s = fighter_under_missile_fire();
    s.units[0].veterancy = 2;
    let landing = s.pending_shots[0].landing;
    advance(&mut s, 12);
    let bank = s.units[0].heading;
    assert!(bank > 0.);
    let goal = [6000., -3000.];
    assert!(s.apply(
        1,
        Order::Command {
            ids: vec![2],
            action: Action::Fast(goal),
            queue: false,
        }
    ));
    while s.tick < landing {
        s.step();
    }
    let peak = s.units[0].heading;
    assert!(peak > bank);
    s.step();
    assert_eq!(s.units[0].orders, [Action::Fast(goal)]);
    assert_eq!(s.units[0].path, [goal]);
    assert!(s.units[0].heading < peak);
}

#[test]
fn an_evacuating_plane_can_finish_its_exit_during_a_break() {
    let mut s = fighter_under_missile_fire();
    let edge = s.map().size * 0.5;
    let u = &mut s.units[0];
    u.air_slot = Some(0);
    u.veterancy = 2;
    u.pos = [edge - 60., 0.];
    u.evacuate(edge * 2.);
    advance(&mut s, 6);
    assert!(s.units[0].evacuating());
    assert!(s.units[0].heading.abs() > 0.01);
    advance(&mut s, 2);
    assert!(s.units.is_empty());
    assert_eq!(s.hangar.len(), 1);
    advance(&mut s, HZ);
    assert_eq!(s.kills, [0, 0]);
}

#[test]
fn a_missile_corrects_for_a_shallow_turn_but_a_hard_break_can_evade_it() {
    let mut launch = aa_match("sdf_horizon", "vanguard_star_fighter", [1000., 0.]);
    launch.units[1].owner = 1;
    launch.units[1].flares_spent = true;
    launch.enable_combat_feedback();
    launch.rng = 0;
    let steer = |s: &mut State, dest| {
        assert!(s.apply(
            1,
            Order::Command {
                ids: vec![2],
                action: Action::Fast(dest),
                queue: false,
            }
        ));
    };
    steer(&mut launch, [6000., 0.]);
    for _ in 0..2 * HZ {
        launch.step();
        if !launch.pending_shots.is_empty() {
            break;
        }
    }
    let report = launch.for_seat(0).combat.pop().unwrap();
    let ShotStage::Flying { aim, landing, .. } = report.source.unwrap().stage else {
        panic!("expected an observed launch")
    };
    for (dest, evade) in [([6000., 400.], false), ([2000., 5000.], true)] {
        let mut s = launch.clone();
        steer(&mut s, dest);
        let mut previous = aim;
        while s.tick + 1 < landing {
            s.step();
            let view = s.for_seat(0);
            let [(id, corrected)] = view.guidance[..] else {
                panic!("expected guidance")
            };
            assert_eq!(id, report.id);
            assert!(distance(previous, corrected) <= 2.001);
            previous = corrected;
        }
        assert!(previous[1] > 20., "the missile must actually steer");
        s.step();
        let view = s.for_seat(0);
        assert!(view.guidance.is_empty());
        if evade {
            assert_eq!(s.units[1].hp, launch.units[1].hp);
            assert_eq!(s.units[1].morale, 100.);
            assert!(distance(s.units[1].pos, previous) > 30.);
            assert_eq!(s.kills, [0, 0]);
        } else {
            let hit = view.combat.last().unwrap().impact.unwrap();
            assert!(hit.pos[1] > 20.);
            assert!(matches!(
                hit.outcome,
                Outcome::Glance | Outcome::Penetration | Outcome::Destroyed
            ));
            assert!(s.units.get(1).is_none_or(|u| u.hp < launch.units[1].hp));
        }
    }
}

#[test]
fn aa_radar_extends_only_plane_contacts_and_allows_long_range_fire() {
    let mut s = aa_match("sdf_horizon", "vanguard_star_fighter", [3600., 0.]);
    assert_eq!(s.for_seat(0).units.len(), 2);
    for _ in 0..2 * HZ {
        s.engage(0, None);
    }
    assert!(s.units[0].shot.is_some());
    for other in ["vanguard_raven_hunter", "vanguard_hunter_tank"] {
        s.units[1].kind = kind(other);
        assert_eq!(s.for_seat(0).units.len(), 1);
    }
    s.units[1].kind = kind("vanguard_star_fighter");
    s.units[0].kind = kind("sdf_sunflare");
    assert_eq!(s.for_seat(0).units.len(), 1);
}

#[test]
fn aa_missile_stock_requires_resupply_and_cannot_attack_ground_units() {
    let mut s = aa_match("vanguard_skyguard", "sdf_falcon_gunship_at", [500., 0.]);
    // Isolate gate resupply from a gunship volley already in flight.
    s.units[1].ammo.fill(0);
    s.units[1].hp = 1000.;
    s.units[0].ammo[0] = 1;
    advance(&mut s, 5 * HZ);
    assert_eq!(s.units[0].ammo, [0]);
    s.units.pop();
    s.units[0].pos = s.map().entries[0][0];
    advance(&mut s, 4 * HZ);
    assert_eq!(s.units[0].ammo, [s.units[0].data().weapons[0].ammo]);
    let mut s = aa_match("vanguard_skyguard", "sdf_bastion_mbt", [1., 0.]);
    assert!(!order(&mut s, 1, Action::Attack(2)));
}

#[test]
fn direct_flyovers_give_ready_aa_a_shot_except_manpads_against_the_fastest_planes() {
    use catalog::AirDefence;
    let units = &catalog().units;
    for aa in units.iter().filter(|u| u.air_defence.is_some()) {
        for plane in units.iter().filter(|u| u.category == "AIR") {
            let expected = aa.air_defence != Some(AirDefence::Manpads) || plane.road < 1800.;
            assert_eq!(
                fired_during_pass(&aa.id, &plane.id, 0., 0),
                expected,
                "{} vs {} at {} km/h",
                aa.id,
                plane.id,
                plane.road,
            );
        }
    }
}

#[test]
fn direct_flyovers_are_consistent_across_scan_phases() {
    for delay in 1..=HZ / 4 {
        for (defender, plane, fired) in [
            ("sdf_manpads", "vanguard_talon_strike", true),
            ("sdf_manpads", "vanguard_talon_interceptor", false),
            ("sdf_cloudguard", "vanguard_talon_interceptor", true),
        ] {
            assert_eq!(
                fired_during_pass(defender, plane, 0., delay),
                fired,
                "{defender} vs {plane}, scan {delay}"
            );
        }
    }
}

#[test]
fn manpads_can_still_fire_at_a_fast_interceptor_that_circles_in_range() {
    let mut s = aa_match("sdf_manpads", "vanguard_talon_interceptor", [-600., 0.]);
    advance(&mut s, 4 * HZ);
    assert!(s.units[0].shot.is_some());
}

fn fired_during_pass(defender: &str, plane: &str, offset: f32, scan: u32) -> bool {
    let mut s = aa_match(defender, plane, [-5000., offset]);
    s.units[0].scan = scan;
    let end = [5000., offset];
    s.units[1].orders.push(Action::Move(end));
    s.units[1].path.push(end);
    // Stop at the far waypoint so circling cannot create a second opportunity.
    let ticks = (10_000. / s.units[1].data().road_mps() * HZ as f32).ceil() as u32;
    for _ in 0..ticks {
        s.step();
        if s.units[0].shot.is_some() {
            return true;
        }
    }
    false
}

#[test]
fn aa_guided_aim_needs_a_continuous_pass() {
    let pass = |offset| fired_during_pass("sdf_cloudguard", "sdf_nova_fighter_asf", offset, 0);
    assert!(pass(0.));
    // Graze the edge of the 1,840 m detection range too briefly to finish aiming.
    assert!(!pass(1820.));
}

#[test]
fn aa_bot_returns_empty_launchers_for_supply_and_calls_a_reserve_commander() {
    let mut s = playing();
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_horizon")
        .unwrap();
    let first = s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].commander)
        .unwrap();
    s.remaining[0][first] = 0;
    s.units.push(Unit {
        id: 1,
        card,
        kind: kind("sdf_horizon"),
        hp: 8.,
        morale: 100.,
        pos: s.map().zones[0].pos,
        ammo: vec![0],
        timers: vec![0.],
        ..Default::default()
    });
    s.next_id = 2;
    s.bot(0);
    assert!(
        matches!(s.units[0].orders.first(), Some(Action::Fast(p)) if s.map().entries[0].contains(p))
    );
    let replacement = s.deliveries[0].card;
    assert_ne!(first, replacement);
    assert!(catalog().units[s.decks[0].cards[replacement].unit].commander);
}

#[test]
fn aa_auto_target_prefers_the_matching_air_class() {
    for (defender, preferred, other) in [
        (
            "sdf_horizon",
            "vanguard_star_fighter",
            "vanguard_raven_hunter",
        ),
        (
            "sdf_cloudguard",
            "vanguard_raven_hunter",
            "vanguard_star_fighter",
        ),
        (
            "sdf_skysweeper",
            "vanguard_raven_hunter",
            "vanguard_infantry",
        ),
    ] {
        let mut s = aa_match(defender, other, [10., 0.]);
        let mut target = s.units[1].clone();
        target.pos = [400., 0.];
        target.kind = kind(preferred);
        target.id = 3;
        s.units.push(target);
        assert!(s.engage(0, None));
        assert_eq!(s.units[0].target, Some(3));
    }
}

#[test]
fn aa_damage_reflects_aircraft_roles_even_against_heavy_fliers() {
    let damage = |defender: &str, target: &str| {
        let setup = aa_match(defender, target, [450., 0.]);
        let mut loss = 0.;
        for seed in 0..32 {
            let mut s = setup.clone();
            s.rng = seed;
            // Hold the target in range so this measures the matchup alone.
            for _ in 0..5 * HZ {
                s.tick += 1;
                s.engage(0, None);
                s.land_shots();
                s.units[0].timers[0] = (s.units[0].timers[0] - STEP).max(0.);
                if !s.units[1].alive() {
                    break;
                }
            }
            // Finish shots fired during the pass without launching another volley.
            for _ in 0..HZ {
                s.tick += 1;
                s.land_shots();
            }
            loss += setup.units[1].hp - s.units[1].hp;
        }
        loss / 32.
    };
    let heli = "vanguard_raven_hunter";
    let plane = "vanguard_star_fighter";
    let gun = damage("sdf_skysweeper", heli);
    assert!(
        gun > 3. && gun > damage("sdf_skysweeper", plane),
        "gun {gun}"
    );
    let guided = damage("sdf_cloudguard", heli);
    assert!(
        guided > 3. && guided > damage("sdf_cloudguard", plane),
        "guided {guided}"
    );
    let heat = damage("sdf_sunflare", plane);
    assert!(
        heat > 3. && heat > damage("sdf_sunflare", heli),
        "heat {heat}"
    );
}

#[test]
fn aa_fighter_spots_air_contacts_at_distance_without_revealing_ground() {
    let mut s = aa_match("sdf_nova_aa", "vanguard_star_fighter", [5800., 0.]);
    for id in ["vanguard_star_fighter", "vanguard_raven_hunter"] {
        s.units[1].kind = kind(id);
        assert_eq!(s.for_seat(0).units.len(), 2);
    }
    s.units[1].kind = kind("vanguard_hunter_tank");
    assert_eq!(s.for_seat(0).units.len(), 1);
    s.units[1].kind = kind("vanguard_star_fighter");
    s.units[1].pos = [8500., 0.];
    assert_eq!(s.for_seat(0).units.len(), 1);
}

#[test]
fn aa_fighters_fire_in_flight_without_rearming_at_a_gate() {
    let mut s = aa_match("vanguard_talon_aa", "sdf_nova_fighter_asf", [2700., 0.]);
    let start = s.units[0].pos;
    let stock = s.units[0].ammo[0];
    advance(&mut s, 2 * HZ);
    assert_ne!(start, s.units[0].pos);
    assert_eq!(s.units[0].ammo[0], stock - 1);
    s.units.truncate(1);
    let gate = s.map().entries[0][0];
    s.units[0].pos = [gate[0] * 0.94, gate[1]];
    assert!(order(&mut s, 1, Action::Fast(gate)));
    advance(&mut s, 5 * HZ);
    assert_eq!(s.units[0].ammo[0], stock - 1);
}

#[test]
fn aa_helicopter_hovers_to_complete_guided_aim_and_ignores_ground_targets() {
    let mut s = aa_match("sdf_falcon_aa", "vanguard_raven_hunter", [950., 0.]);
    s.units[1].timers.fill(10.); // Keep immediate return fire out of this timing check.
    let stock = s.units[0].ammo[0];
    advance(&mut s, 4 * HZ);
    assert_eq!(s.units[0].ammo[0], stock);
    advance(&mut s, HZ);
    assert_eq!(s.units[0].ammo[0], stock - 1);
    assert_eq!(s.units[0].pos, [0., 0.]);
    let mut s = aa_match("vanguard_raven_aa", "sdf_bastion_mbt", [100., 0.]);
    assert!(s.visible(&s.units[1]));
    assert!(!order(&mut s, 1, Action::Attack(2)));
    advance(&mut s, 6 * HZ);
    assert!(s.units[0].shot.is_none());
}

fn fighter_card(s: &State) -> usize {
    s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_nova_aa")
        .unwrap()
}

#[test]
fn airwing_group_requires_distinct_ready_planes_and_queues_them_in_selection_order() {
    let mut s = playing();
    let card = fighter_card(&s);
    s.remaining[0][card] = 2;
    for _ in 0..2 {
        assert!(s.apply(0, Order::BuyPlane(card)));
    }
    let first = s.hangar[0].id;
    let second = s.hangar[1].id;
    let launch = |ids| Order::LaunchPlanes {
        ids,
        pos: [50., 80.],
        gate: Some(1),
        movement: Travel::Fast,
    };
    s.hangar[1].ready = HZ;
    let before = s.clone();
    for ids in [
        vec![],
        vec![first, first],
        vec![first, second],
        vec![first, 0],
    ] {
        assert!(!s.apply(0, launch(ids)));
        assert_eq!(s, before);
    }
    advance(&mut s, HZ);
    assert!(s.apply(0, launch(vec![second, first])));
    assert!(s.hangar.is_empty());
    assert_eq!(s.deliveries.len(), 2);
    for (i, d) in s.deliveries.iter().enumerate() {
        assert_eq!(d.crew.unwrap().slot, 1 - i);
        assert_eq!(d.tick, s.tick + (i as u32 + 1) * 3 * HZ);
        assert_eq!((d.gate, d.pos, d.movement), (1, [50., 80.], Travel::Fast));
    }
}

#[test]
fn airwing_purchase_reserves_one_ready_plane_without_a_delivery() {
    let mut s = playing();
    let card = fighter_card(&s);
    let stock = s.remaining[0][card];
    let balance = s.credits[0] - s.decks[0].cards[card].cost();
    assert!(s.apply(0, Order::BuyPlane(card)));
    advance(&mut s, 4 * HZ);
    assert!(s.units.is_empty() && s.deliveries.is_empty());
    assert_eq!(s.hangar.len(), 1);
    let plane = &s.hangar[0];
    assert_eq!((plane.owner, plane.card), (0, card));
    assert_eq!(plane.crew.veterancy, s.decks[0].cards[card].veterancy);
    let id = plane.id;
    assert!(s.apply(0, relaunch(id)));
    assert_eq!(s.deliveries[0].card, card);
    assert_eq!(s.remaining[0][card], stock - 1);
    assert_eq!(s.credits[0], balance);
}

#[test]
fn airwing_rejects_invalid_cards_and_missing_stock_or_funds_without_charging() {
    let mut s = playing();
    let card = fighter_card(&s);
    let before = s.clone();
    assert!(!s.apply(0, Order::BuyPlane(usize::MAX)));
    assert!(!s.apply(0, Order::BuyPlane(0)));
    assert_eq!(s, before);
    s.remaining[0][card] = 0;
    let empty = s.clone();
    assert!(!s.apply(0, Order::BuyPlane(card)));
    assert_eq!(s, empty);
    s = before;
    s.credits[0] = 0;
    let before = s.clone();
    assert!(!s.apply(0, Order::BuyPlane(card)));
    assert_eq!(s, before);
}

#[test]
fn ten_planes_cannot_be_bought_in_a_wave_even_before_delivery() {
    let mut s = playing();
    let card = fighter_card(&s);
    s.credits[0] = 10000;
    s.remaining[0][card] = 10;
    let wave = |count| Order::Wave(vec![(card, [0., 0.]); count]);
    let before = s.clone();
    assert!(!s.apply(0, wave(10)));
    assert_eq!(s, before);
    assert!(s.apply(0, wave(9)));
    assert!(!s.apply(0, wave(1)));
    assert!(!s.apply(0, Order::BuyPlane(card)));
}

fn with_fighter() -> State {
    let mut s = State::default();
    let card = fighter_card(&s);
    let pos = s.map().entries[0][0];
    assert!(s.apply(0, Order::Buy { card, pos }));
    assert!(s.units.is_empty());
    let id = s.hangar[0].id;
    assert!(!order(&mut s, id, Action::Evacuate));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Ready));
    }
    assert!(s.apply(0, relaunch(id)));
    advance(&mut s, 3 * HZ);
    s.units[0].stop();
    s.units[0].born = 0;
    s.tick = 0;
    s.units[0].pos = [0., 0.];
    s
}

fn relaunch(id: u32) -> Order {
    Order::Relaunch {
        id,
        pos: [0., 0.],
        gate: Some(1),
        movement: Travel::Normal,
    }
}

#[test]
fn automatic_evac_uses_strict_health_threshold_and_the_last_round() {
    let mut s = with_fighter();
    let id = s.units[0].id;
    s.units[0].hp = s.units[0].data().hp / 4.;
    s.step();
    assert!(!s.units[0].evacuating());
    s.units[0].hp -= 0.01;
    s.step();
    assert!(s.units[0].evacuating());
    assert!(!order(&mut s, id, Action::Stop));
    assert!(!order(&mut s, id, Action::Move([0., 0.])));
    // It is still flying away from home while banking into the evacuation.
    assert!(s.units[0].pos[0] > 0.);
    advance(&mut s, 5 * HZ);
    assert!(s.units[0].pos[0] < 0.);

    let mut s = with_fighter();
    let u = &mut s.units[0];
    u.kind = kind("sdf_nova_fighter_asf");
    u.ammo = vec![0, 1];
    u.timers = vec![0.; 2];
    s.step();
    assert!(!s.units[0].evacuating());
    s.units[0].ammo.fill(0);
    s.step();
    assert!(s.units[0].evacuating());
    let mut heli = aa_match(
        "sdf_falcon_gunship_at",
        "vanguard_star_fighter",
        [20_000., 0.],
    );
    assert!(!order(&mut heli, 1, Action::Evacuate));
}

#[test]
fn low_fuel_reserves_the_flight_home_and_counts_return_time() {
    let mut s = with_fighter();
    let total = s.units[0].data().fuel_ticks();
    s.units[0].pos[0] = -s.map().size * 0.45;
    s.tick = total * 85 / 100 - 2;
    s.step();
    assert!(!s.units[0].evacuating());
    s.step();
    assert!(s.units[0].evacuating());
    let flight = (s.map().size * 0.05 / s.units[0].data().road_mps() * HZ as f32).ceil() as u32;
    advance(&mut s, flight);
    assert!(s.units[0].evacuating());
    advance(&mut s, 4 * HZ + 1);
    assert_eq!(s.hangar[0].service, Service::Refuel);
    assert!(s.hangar[0].ready > total * 85 / 100 + 102 * HZ);
    let mut s = with_fighter();
    s.units[0].pos[0] = s.map().size * 0.5;
    let home = (s.map().size / s.units[0].data().road_mps() * HZ as f32).ceil() as u32;
    s.tick = total - home;
    s.step();
    assert!(s.units[0].evacuating());
    assert_eq!(s.units[0].fuel_left(s.tick), home - 1);
}

#[test]
fn concurrent_service_uses_the_longest_job_and_preserves_the_crew() {
    let mut s = with_fighter();
    let u = &mut s.units[0];
    let half = u.data().fuel_ticks() / 2;
    u.ammo[0] /= 2;
    u.hp *= 0.75;
    let a = u.service(half);
    assert_eq!((a.service, a.ready - half), (Service::Refuel, 60 * HZ));
    assert_eq!(a.service_until[Service::Refuel as usize], a.ready);
    assert_eq!(a.service_until[Service::Repair as usize], half + 45 * HZ);
    assert!((half..a.ready).contains(&a.service_until[Service::Rearm as usize]));
    u.ammo.fill(0);
    let a = u.service(half);
    assert_eq!((a.service, a.ready - half), (Service::Rearm, 90 * HZ));
    u.hp = u.data().hp * 0.25;
    let a = u.service(half);
    assert_eq!((a.service, a.ready - half), (Service::Repair, 135 * HZ));

    let card = fighter_card(&s);
    let stock = s.remaining[0][card];
    let id = s.units[0].id;
    s.units[0].kills = 4;
    s.units[0].points_destroyed = 620;
    s.units[0].promotion_points = 17;
    s.units[0].veterancy = 1;
    s.units[0].pos[0] = -s.map().size * 0.5 + 1.;
    s.units[0].heading = PI;
    assert!(order(&mut s, id, Action::Evacuate));
    s.step();
    assert!(s.units.is_empty());
    assert_eq!(s.kills, [0, 0]);
    assert!(s.for_seat(1).hangar.is_empty());
    assert_eq!(s.hangar[0].ready, s.tick + 135 * HZ);
    advance(&mut s, 135 * HZ - 1);
    assert!(!s.apply(0, relaunch(id)));
    s.step();
    s.credits[0] = 0;
    assert_eq!(s.remaining[0][card], stock);
    assert!(!s.apply(
        0,
        Order::Buy {
            card,
            pos: [0., 0.]
        }
    ));
    assert!(!s.apply(1, relaunch(id)));
    assert!(!s.apply(
        0,
        Order::Relaunch {
            id,
            pos: [f32::NAN, 0.],
            gate: None,
            movement: Travel::Normal
        }
    ));
    assert!(s.apply(0, relaunch(id)));
    assert!(!s.apply(0, relaunch(id)));
    assert!(s.hangar.is_empty());
    assert_eq!(s.deliveries[0].gate, 1);
    advance(&mut s, 3 * HZ);
    let u = &s.units[0];
    assert_ne!(u.id, id);
    assert_eq!((u.air_slot, u.veterancy, u.kills), (Some(0), 1, 4));
    assert_eq!(u.points_destroyed, 620);
    assert_eq!(u.promotion_points, 17);
    assert_eq!(u.hp, u.data().hp);
    assert_eq!(u.ammo[0], u.data().weapons[0].ammo);
    assert_eq!(u.fuel_left(s.tick), u.data().fuel_ticks());
    assert_eq!(s.remaining[0][card], stock);
    assert_eq!(s.credits[0], 0);
}

#[test]
fn service_and_ready_planes_hold_slots_until_destroyed() {
    let mut s = with_fighter();
    let card = fighter_card(&s);
    s.remaining[0][card] = 9;
    s.credits[0] = 10000;
    let buy = Order::Buy {
        card,
        pos: [0., 0.],
    };
    assert!(s.apply(0, Order::Wave(vec![(card, [0., 0.]); 8])));
    let id = s.units[0].id;
    s.units[0].pos[0] = -s.map().size * 0.5 + 1.;
    s.units[0].heading = PI;
    assert!(order(&mut s, id, Action::Evacuate));
    s.step();
    assert!(!s.apply(0, buy.clone()));
    advance(&mut s, HZ);
    assert!(!s.apply(0, buy.clone()));
    assert!(s.apply(0, relaunch(id)));
    assert_eq!(s.air_slots(0).count(), 9);
    advance(&mut s, 30 * HZ);
    let id = s.units[0].id;
    let slot = s.units[0].air_slot;
    assert!(order(&mut s, id, Action::Evacuate));
    s.units[0].hp = 0.;
    s.step();
    assert!(s.hangar.is_empty());
    assert_eq!(s.air_slots(0).count(), 8);
    assert!(s.apply(0, buy));
    assert_eq!(s.deliveries[0].crew.unwrap().slot, slot.unwrap());
    assert_eq!(s.remaining[0][card], 0);
}

#[test]
fn manpads_see_and_engage_helicopters_at_full_range_without_extending_plane_range() {
    for target in [
        "sdf_grav_lander",
        "sdf_falcon_gunship_at",
        "vanguard_raven_hunter",
    ] {
        let mut s = aa_match("sdf_manpads", target, [2100., 0.]);
        assert!(s.visible(&s.units[1]), "{target}");
        advance(&mut s, HZ);
        assert_eq!(s.units[0].ammo, [2], "{target}");
        let mut far = aa_match("sdf_manpads", target, [2101., 0.]);
        assert!(!far.engage(0, None));
    }
    let mut s = aa_match("vanguard_manpads", "sdf_nova_aa", [751., 0.]);
    assert!(s.visible(&s.units[1]));
    assert!(!s.engage(0, None));
    s.units[1].pos[0] = 750.;
    s.tick += HZ / 4; // Allow the next AA target scan.
    assert!(s.engage(0, None));
    let mut ground = aa_match("vanguard_manpads", "sdf_bastion_mbt", [10., 0.]);
    assert!(!ground.engage(0, None));
}

#[test]
fn manpads_reveal_their_launch_in_the_open_but_not_under_a_canopy() {
    for team in ["sdf_manpads_reserve", "sdf_manpads", "sdf_manpads_sf"] {
        for helicopter in [
            "vanguard_raven_hunter",
            "sdf_falcon_gunship_rotary",
            "sdf_falcon_aa",
        ] {
            let mut s = aa_match(team, helicopter, [1200., 0.]);
            let map = maps::get(s.map_id);
            for pos in [map.entries[0][1], map.parks[1].centre(map.size / 100.)] {
                s.units[0].pos = pos;
                s.units[1].pos = [pos[0] + 1200., pos[1]];
                s.units[0].aim = 0;
                s.units[0].timers[0] = 0.;
                s.units[0].shot = None;
                for _ in 0..HZ - 1 {
                    s.tick += 1;
                    assert!(s.engage(0, None));
                    assert!(!s.visible(&s.units[0]));
                }
                s.tick += 1;
                assert!(s.engage(0, None));
                assert!(s.units[0].shot.is_some());
                assert_eq!(
                    s.for_seat(1).units.len(),
                    if map.cover(pos) > maps::WOODLAND_THRESHOLD {
                        1
                    } else {
                        2
                    },
                    "{team} / {helicopter} at {pos:?}"
                );
                s.tick += 3 * HZ;
                assert_eq!(s.for_seat(1).units.len(), 1);
            }
        }
    }
}

#[test]
fn two_trees_screen_a_woodland_squad_from_the_open_field_on_black_isle() {
    // This lane passes two trunks, at x = -3550 and -3539, before leaving the wood.
    let woods = [-3576., 812.];
    let field = [-3504., 812.];
    let mut s = aa_match("sdf_trooper_mech", "sdf_trooper_mech", field);
    s.units[0].pos = woods;
    s.units[1].owner = 1;
    assert!(s.map().walkable(woods) && s.map().walkable(field));
    assert_eq!(s.units[0].concealment_delay(&s), Some(0));
    assert_eq!(s.units[1].concealment_delay(&s), None);
    assert!(s.clear_sight(woods, field));
    assert!(!s.clear_sight(field, woods));
    assert_eq!(s.for_seat(0).units.len(), 2);
    assert_eq!(s.for_seat(1).units.len(), 1);

    // After a 2.5 m sidestep the ray passes 1.12 m and 1.55 m from the
    // trunk centres. It misses the trunks but still clips both crowns.
    s.units[1].pos = [field[0], field[1] + 2.5];
    assert!(s.clear_sight(woods, s.units[1].pos));
    assert!(!s.clear_sight(s.units[1].pos, woods));
    assert_eq!(s.for_seat(1).units.len(), 1);

    // At 4 m the observer clears one crown and can now see into the wood.
    s.units[1].pos = [field[0], field[1] + 4.];
    assert_eq!(s.units[1].concealment_delay(&s), None);
    assert!(s.clear_sight(s.units[1].pos, woods));
    assert_eq!(s.for_seat(1).units.len(), 2);
}

#[test]
fn a_single_tree_leaves_detection_up_to_the_woodland_stealth_bonus() {
    let woods = [-3576., 812.];
    let mut s = aa_match("sdf_trooper_mech", "sdf_trooper_mech", [-3062., 839.]);
    s.units[0].pos = woods;
    s.units[1].owner = 1;
    // The same treeline seen past one trunk. Good becomes Very Good
    // in cover, giving a detection limit of 660 m before terrain, 515.54 m here.
    assert!(s.clear_sight(s.units[1].pos, woods));
    assert!(s.visible(&s.units[0]));
    s.units[1].pos[0] += 1.;
    assert!(s.clear_sight(s.units[1].pos, woods));
    assert!(!s.visible(&s.units[0]));
    assert!(s.visible(&s.units[1]));
    s.units[0].shot = Some((s.tick, s.units[1].pos));
    assert!(s.visible(&s.units[0]));
    s.tick += 3 * HZ;
    assert!(!s.visible(&s.units[0]));
}

#[test]
fn overhead_observers_cannot_pick_out_the_squad_at_the_treeline_or_in_a_house() {
    for id in [
        "sdf_falcon_gunship_at",
        "vanguard_star_fighter",
        "vanguard_scout_skimmer",
        "vanguard_swift_skimmer_auto",
    ] {
        let mut s = aa_match("sdf_trooper_mech", id, [-3062., 839.]);
        s.units[1].owner = 1;
        s.units[0].pos = [-3576., 812.];
        assert!(s.clear_sight(s.units[1].pos, s.units[0].pos));
        assert_eq!(s.for_seat(1).units.len(), 1, "{id} into foliage");
        assert_eq!(s.for_seat(0).units.len(), 2, "looking up at {id}");
        s.units[0].shot = Some((s.tick, s.units[1].pos));
        assert!(!s.visible(&s.units[0]), "{id} after a shot");
        s.units[0].shot = None;
        let house = s.building(0).unwrap().pos;
        s.units[0].building = Some(0);
        s.units[0].pos = house;
        s.units[1].pos = [house[0] + 240., house[1]];
        assert!(!s.visible(&s.units[0]), "{id} into a garrison");
        assert!(s.visible(&s.units[1]), "from the garrison at {id}");
    }
}

#[test]
fn overhead_sight_reaches_only_a_hundred_metres_into_cover_and_keeps_open_ground() {
    for id in ["sdf_falcon_gunship_at", "vanguard_star_fighter"] {
        let mut s = aa_match("sdf_bastion_mbt", id, [0., 0.]);
        for pos in [[-3576., 812.], s.building(0).unwrap().pos] {
            s.units[0].pos = pos;
            s.units[1].pos = [pos[0] + 100., pos[1]];
            assert!(s.visible(&s.units[0]), "{id} at 100m");
            s.units[1].pos[0] += 1.;
            assert!(!s.visible(&s.units[0]), "{id} at 101m");
        }
        s.units[0].pos = s.map().entries[0][1];
        s.units[1].pos = [s.units[0].pos[0] + 500., s.units[0].pos[1]];
        assert!(s.visible(&s.units[0]), "{id} in the open");
    }
}

#[test]
fn infantry_have_a_clear_overhead_shot_at_a_skimmer_from_a_screened_garrison() {
    let mut s = aa_match("sdf_trooper_mech", "vanguard_swift_skimmer_auto", [0., 0.]);
    let p = s.building(0).unwrap().pos;
    s.units[0].pos = p;
    s.units[0].building = Some(0);
    let target = (0..16)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 16.;
            [p[0] + angle.cos() * 270., p[1] + angle.sin() * 270.]
        })
        .find(|&q| s.map().walkable(q) && !s.clear_sight(p, q))
        .unwrap();
    s.units[1].pos = target;
    assert!(s.visible(&s.units[1]));
    assert!(!s.attack_blocked(&s.units[0], 2));
    assert!(order(&mut s, 1, Action::Attack(2)));
    assert!(s.engage(0, Some(Action::Attack(2))));
    assert!(s.units[0].aim > 0);
    s.units[1].kind = kind("vanguard_apc");
    assert!(!s.visible(&s.units[1]));
}

#[test]
fn forest_conceals_a_quiet_manpads_team_at_close_range() {
    let mut s = aa_match("sdf_manpads", "vanguard_raven_hunter", [500., 0.]);
    let map = s.map();
    let open = map.entries[0][1];
    let woods = map.parks[1].centre(map.size / 100.);
    for (pos, seen) in [(open, true), (woods, false)] {
        s.units[0].pos = pos;
        s.units[1].pos = [pos[0] + 500., pos[1]];
        assert_eq!(s.visible(&s.units[0]), seen);
    }
}

#[test]
fn infantry_cover_hides_commanders_and_squads_until_they_fire() {
    let mut s = aa_match("sdf_command_squad", "vanguard_raven_hunter", [500., 0.]);
    // A landed helicopter looks down an open street using ground LOS.
    s.units[1].landing_ticks = LANDING_TICKS;
    let pos = s.building(8).unwrap().pos;
    s.units[0].pos = pos;
    s.units[0].building = Some(8);
    s.units[1].pos = [pos[0] + 500., pos[1]];
    let mut commanders = 0;
    for (kind, data) in catalog().units.iter().enumerate() {
        s.units[0].kind = kind;
        if data.category != "INF" || !s.units[0].on_foot() {
            continue;
        }
        commanders += usize::from(data.commander);
        assert!(!s.visible(&s.units[0]), "{}", data.id);
        s.units[0].shot = Some((s.tick, s.units[1].pos));
        assert!(s.visible(&s.units[0]), "{}", data.id);
        s.tick += 3 * HZ;
        assert!(!s.visible(&s.units[0]), "{}", data.id);
    }
    assert_eq!(commanders, 2);
}

#[test]
fn canopy_screens_ground_troops_and_vehicles_while_open_defences_only_hide_troops() {
    let mut s = aa_match("vanguard_command_squad", "sdf_falcon_gunship_at", [0., 0.]);
    let map = s.map();
    let open = map.entries[0][1];
    let centre = map.parks[1].centre(map.size / 100.);
    let woods = (0..400)
        .map(|i| [centre[0] + i as f32 * 50., centre[1]])
        .find(|&p| (0.4..0.55).contains(&map.cover(p)))
        .unwrap();
    for (pos, seen) in [(woods, false), (open, true)] {
        s.units[0].pos = pos;
        s.units[1].pos = [pos[0] + 600., pos[1]];
        for id in [
            "sdf_command_squad",
            "vanguard_command_squad",
            "sdf_trooper",
            "vanguard_infantry",
        ] {
            s.units[0].kind = kind(id);
            assert_eq!(s.visible(&s.units[0]), seen, "{id}");
        }
        for id in [
            "sdf_bastion_commander",
            "vanguard_command_skimmer",
            "vanguard_apc",
        ] {
            s.units[0].kind = kind(id);
            assert_eq!(s.visible(&s.units[0]), seen, "{id}");
        }
    }
    s.units[0].kind = kind("vanguard_command_squad");
    s.dig_in(0);
    assert_eq!(s.for_seat(1).units.len(), 1);
    s.units[1].pos[0] = open[0] + 300.;
    assert_eq!(s.for_seat(1).units.len(), 2);
}

#[test]
fn infantry_cover_conceals_a_dug_in_commander_from_ground_observers() {
    let mut s = aa_match("sdf_command_squad", "vanguard_infantry", [0., 0.]);
    let open = s.map().entries[0][1];
    s.units[0].pos = open;
    s.units[1].pos = [open[0] + 700., open[1]];
    assert!(s.visible(&s.units[0]));
    s.dig_in(0);
    assert!(!s.visible(&s.units[0]));
    s.units[0].shot = Some((s.tick, s.units[1].pos));
    assert!(s.visible(&s.units[0]));
}

#[test]
fn guided_air_optics_keep_air_contacts_without_providing_sniper_ground_sight() {
    for id in [
        "sdf_cloudguard",
        "vanguard_skyguard",
        "sdf_falcon_aa",
        "vanguard_raven_aa",
    ] {
        let mut s = aa_match(id, "sdf_bastion_mbt", [0., 0.]);
        let open = s.map().entries[0][1];
        s.units[0].pos = open;
        s.units[1].pos = [open[0] + 1700., open[1]];
        assert_eq!(s.units[0].data().sight, 1650., "{id}");
        assert!(!s.visible(&s.units[1]), "{id}");
        for target in ["vanguard_raven_hunter", "sdf_nova_fighter_asf"] {
            s.units[1].kind = kind(target);
            assert!(s.visible(&s.units[1]), "{id} / {target}");
        }
        // A Medium-stealth Falcon is visible at 75% of the 2,000 m air optics.
        s.units[1].kind = kind("sdf_falcon_gunship_at");
        assert!(!s.visible(&s.units[1]), "{id}");
        s.units[1].pos[0] = open[0] + 1500.;
        assert!(s.visible(&s.units[1]), "{id}");
    }
}

#[test]
fn normal_optics_respect_open_ground_stealth_at_the_contact_boundary() {
    let mut s = aa_match("sdf_falcon_gunship_rotary", "sdf_bastion_mbt", [0., 0.]);
    let open = s.map().entries[0][1];
    assert_eq!(s.map().cover(open), 0.);
    assert_eq!(s.units[0].data().sight, 1500.);
    s.units[1].pos = open;
    for (target, limit) in [
        ("sdf_bastion_mbt", 1500.),
        ("vanguard_hunter_tank", 1380.),
        ("sdf_hwt_missile", 1125.),
        ("sdf_trooper", 780.),
        ("vanguard_command_squad", 780.),
        ("sdf_stormtrooper", 780.),
        ("vanguard_infantry_recon", 780.),
        ("sdf_manpads", 600.),
        ("sdf_sniper_team", 375.),
        ("vanguard_recon_sniper", 375.),
    ] {
        s.units[1].kind = kind(target);
        s.units[0].pos = [open[0] + limit, open[1]];
        assert!(s.visible(&s.units[1]), "{target}");
        s.units[0].pos[0] += 1.;
        assert!(!s.visible(&s.units[1]), "{target}");
    }
}

#[test]
fn quiet_cover_advances_one_stealth_tier_up_to_exceptional() {
    let mut s = aa_match("sdf_trooper", "vanguard_raven_hunter", [0., 0.]);
    // A landed helicopter looks down an open street using ground LOS.
    s.units[1].landing_ticks = LANDING_TICKS;
    let pos = s.building(8).unwrap().pos;
    s.units[0].pos = pos;
    s.units[0].building = Some(8);
    // A building halves vehicle observation range before the squad's stealth.
    for (id, limit) in [
        ("sdf_hwt_missile", 429.), // Medium to Good
        ("sdf_trooper", 330.),     // Good to Very Good
        ("vanguard_command_squad", 330.),
        ("sdf_manpads", 206.25), // Very Good to Exceptional
        ("vanguard_recon_sniper", 206.25),
    ] {
        s.units[0].kind = kind(id);
        s.units[1].pos = [pos[0] + limit, pos[1]];
        assert!(s.visible(&s.units[0]), "{id}");
        s.units[1].pos[0] += 1.;
        assert!(!s.visible(&s.units[0]), "{id}");
    }
}

#[test]
fn command_card_deployments_consume_one_slot_and_one_purchase_at_a_time() {
    for (category, count) in [("INF", 3), ("LOG", 2), ("TNK", 1)] {
        let mut s = State::default();
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| {
                let u = &catalog().units[c.unit];
                u.commander && u.category == category
            })
            .unwrap();
        let cost = s.decks[0].cards[card].cost();
        let pos = s.map().entries[0][1];
        for n in 1..=count {
            assert!(s.apply(0, Order::Buy { card, pos }));
            assert_eq!(s.credits[0], START_CREDITS - n * cost);
            assert_eq!(s.remaining[0][card], count - n);
        }
        assert!(!s.apply(0, Order::Buy { card, pos }));
        assert_eq!(
            s.units.iter().filter(|u| u.data().commander).count(),
            count as usize
        );
    }
}

#[test]
fn cpu_commanders_open_on_distinct_flags_and_dont_overbuy() {
    for deck in &catalog().starters {
        let mut s = State::default();
        assert!(s.apply(0, Order::Deck(deck.clone())));
        s.bot(0);
        assert!(s.apply(1, Order::Ready));
        s.bot(0);
        let mut targets = Vec::new();
        let mut flyers = 0;
        for u in s.units.iter().filter(|u| u.data().commander) {
            let mover = u.mounted.map_or(u, |id| &s.units[s.index(id).unwrap()]);
            flyers += usize::from(mover.can_fly());
            let dest = *mover.path.last().expect("assigned to an opening flag");
            assert!(!targets.contains(&dest), "{}", deck.id);
            targets.push(dest);
        }
        let has_lift = deck
            .cards
            .iter()
            .any(|c| catalog().units[c.unit].helicopter && catalog().units[c.unit].commander);
        if !has_lift {
            assert!(
                s.units
                    .iter()
                    .any(|u| u.data().commander && u.mounted.is_some()),
                "{} needs an infantry commander for the third flag",
                deck.id
            );
        }
        assert_eq!(flyers, usize::from(has_lift), "{}", deck.id);
        assert_eq!(targets.len(), if has_lift { 2 } else { 3 }, "{}", deck.id);
        assert!(
            !s.deliveries
                .iter()
                .any(|d| catalog().units[deck.cards[d.card].unit].commander)
        );
    }
}

#[test]
fn command_helicopter_must_land_before_capturing_and_lift_before_moving() {
    let mut s = aa_match("sdf_command_lift", "vanguard_infantry", [0., 0.]);
    s.units.truncate(1);
    let flag = s.map().zones[0].pos;
    s.units[0].pos = flag;
    assert!(s.units[0].airborne());
    advance(&mut s, 2 * HZ - 1);
    assert_eq!(s.zones[0].capturing, None);
    assert!(s.units[0].airborne());
    s.step();
    assert!(!s.units[0].airborne());
    assert_eq!(s.zones[0].capturing, Some(0));
    advance(&mut s, 3 * HZ - 1);
    assert_eq!(s.zones[0].owner, Some(0));
    let water = [-0.10, -0.15].map(|v| v * s.map().size);
    assert!(!s.map().walkable(water));
    assert!(order(&mut s, 1, Action::Fast(water)));
    s.step();
    assert!(s.units[0].airborne());
    advance(&mut s, 2 * HZ - 1);
    assert_eq!(s.units[0].pos, flag);
    s.step();
    assert_ne!(s.units[0].pos, flag);
    assert_eq!(s.zones[0].owner, Some(0));
}

#[test]
fn airlifted_command_squads_must_unload_then_can_reboard() {
    for deck in &catalog().starters {
        let Some(card) = deck.cards.iter().position(|c| {
            catalog().units[c.unit].commander
                && c.transport.is_some_and(|i| catalog().units[i].helicopter)
        }) else {
            continue;
        };
        let mut s = State::default();
        assert!(s.apply(0, Order::Deck(deck.clone())));
        assert!(s.apply(
            0,
            Order::Buy {
                card,
                pos: s.map().entries[0][1]
            }
        ));
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        let pos = s.map().zones[0].pos;
        for u in &mut s.units {
            u.pos = pos;
        }
        advance(&mut s, 5 * HZ);
        assert_eq!(s.zones[0].capturing, None);
        assert_eq!(s.zones[0].owner, None);
        assert!(s.units[0].airborne());
        for _ in 0..22 * HZ {
            s.bot(0);
            s.step();
        }
        assert_eq!(s.zones[0].owner, Some(0));
        assert_eq!(s.units[1].mounted, Some(s.units[0].id));
        assert!(matches!(s.units[0].orders.first(), Some(Action::Fast(_))));
    }
}

#[test]
fn command_helicopter_flyby_cannot_contest_a_capture() {
    let mut s = aa_match("vanguard_command_lift", "sdf_command_squad", [0., 0.]);
    let flag = s.map().zones[0].pos;
    for u in &mut s.units {
        u.pos = flag;
        u.ammo.fill(0);
    }
    assert!(order(&mut s, 1, Action::Fast([flag[0] + 4000., flag[1]])));
    advance(&mut s, 3 * HZ);
    assert_eq!(s.zones[0].owner, Some(1));
    assert_eq!(s.units[0].landing_ticks, 0);
    assert!(!s.zones[0].contested);
}

#[test]
fn bot_counts_a_queued_replacement_and_does_not_duplicate_its_target() {
    let mut s = State::default();
    assert!(s.apply(0, Order::Deck(catalog().starters[3].clone())));
    s.bot(0);
    assert!(s.apply(1, Order::Ready));
    s.units.retain(|u| !(u.data().commander && u.can_fly()));
    s.credits[0] = 500;
    s.bot(0);
    s.credits[0] = 500;
    s.bot(0);
    let queued: Vec<_> = s
        .deliveries
        .iter()
        .filter(|d| catalog().units[s.decks[0].cards[d.card].unit].commander)
        .collect();
    assert_eq!(queued.len(), 1);
    let survivor = s.units.iter().find(|u| u.data().commander).unwrap();
    assert_ne!(survivor.path.last(), Some(&queued[0].pos));
}

#[test]
fn cpu_holds_a_valuable_flag_until_losing_its_scoring_majority() {
    let mut s = State::default();
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_command_rover")
        .unwrap();
    assert!(s.apply(
        0,
        Order::Buy {
            card,
            pos: s.map().entries[0][1]
        }
    ));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Ready));
    }
    s.units[0].pos = s.map().zones[5].pos;
    for j in [0, 2, 4, 5] {
        s.zones[j].owner = Some(0);
    }
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.zones[4].contested = true;
    s.bot(0);
    assert!(matches!(s.units[0].orders.first(), Some(Action::Fast(_))));
}

#[test]
fn cpu_pushes_beyond_a_secure_middle_with_a_commander_and_spare_armour() {
    for opponent in [None, Some(1)] {
        let mut s = tactical_fixture(&[
            "sdf_command_rover",
            "sdf_command_rover",
            "sdf_bastion_mbt",
            "sdf_bastion_mbt",
        ]);
        s.tick = 10 * INCOME_TICKS;
        s.scores = [650, 150];
        for (j, c) in s.zones.iter_mut().enumerate() {
            c.owner = if matches!(j, 1 | 3) {
                opponent
            } else {
                Some(0)
            };
        }
        let map = maps::get(s.map_id);
        for (u, j) in s.units.iter_mut().zip([4, 6, 5, 5]) {
            u.card = s.decks[0]
                .cards
                .iter()
                .position(|c| c.unit == u.kind)
                .unwrap();
            u.pos = map.zones[j].pos;
            u.hp = u.data().hp;
        }
        s.bot(0);
        let mut advances = s.units[..2].iter().filter_map(|u| u.path.last());
        let dest = *advances.next().expect("a commander should leave midfield");
        assert!(advances.next().is_none());
        let target = [1, 3]
            .map(|j| &map.zones[j])
            .into_iter()
            .find(|z| inside(dest, z.pos, z.size))
            .unwrap();
        assert!(s.units[2].orders.is_empty(), "keep a guard at Abbey");
        assert!(
            s.units[3]
                .path
                .last()
                .is_some_and(|&p| inside(p, target.pos, target.size))
        );
    }
}

#[test]
fn cpu_transport_crosses_friendly_flag_and_reboards_after_contact() {
    let mut s = squad();
    let (carrier, squad) = (s.units[0].id, s.units[1].id);
    let start = s.map().zones[0].pos;
    let dest = s.map().zones[4].pos;
    s.zones[0].owner = Some(0);
    for u in &mut s.units {
        u.pos = start;
    }
    s.credits[0] = 0;
    assert!(order(&mut s, carrier, Action::Fast(dest)));
    s.bot(0);
    assert_eq!(s.units[1].mounted, Some(carrier));
    let enemy = Unit {
        id: s.next_id,
        owner: 1,
        team: 1,
        pos: start,
        ..s.units[0].clone()
    };
    s.units.push(enemy);
    s.next_id += 1;
    s.bot(0);
    assert_eq!(s.units[1].mounted, None);
    s.bot(0);
    assert!(s.units[1].orders.is_empty());
    assert!(!s.units[0].returning);
    s.units.pop();
    s.bot(0);
    assert_eq!(s.units[1].orders.first(), Some(&Action::Mount(carrier)));
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].mounted, Some(carrier));
    s.tick = INCOME_TICKS;
    s.bot(0);
    assert_eq!(s.units[0].orders.first(), Some(&Action::Fast(dest)));
    s.units[0].pos = dest;
    s.bot(0);
    assert_eq!(s.units[1].mounted, None);
    assert_eq!(s.units[1].id, squad);
}

#[test]
fn cpu_keeps_the_only_ground_guard_on_a_valuable_flag() {
    let mut s = State::default();
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| {
            let u = &catalog().units[c.unit];
            u.category == "TNK" && !u.commander
        })
        .unwrap();
    assert!(s.apply(
        0,
        Order::Buy {
            card,
            pos: s.map().entries[0][0]
        }
    ));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Ready));
    }
    s.units[0].pos = s.map().zones[4].pos;
    s.zones[4].owner = Some(0);
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn cpu_fills_a_missing_infantry_role_before_adding_more_armour() {
    let mut s = playing();
    for (i, c) in s.decks[0].cards.iter().enumerate() {
        let u = &catalog().units[c.unit];
        if u.commander || !matches!(u.category.as_str(), "INF" | "TNK") {
            s.remaining[0][i] = 0;
        }
    }
    s.credits[0] = 500;
    s.bot(0);
    let first = s.decks[0].cards[s.deliveries[0].card];
    assert_eq!(catalog().units[first.unit].category, "INF");
}

#[test]
fn cpu_motorised_and_scout_transports_use_fast_move_on_long_trips() {
    for index in [5, 7] {
        let mut s = State::default();
        let deck = catalog().starters[index].clone();
        assert!(s.apply(0, Order::Deck(deck)));
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| {
                let u = &catalog().units[c.unit];
                u.category == "INF" && !u.commander && c.transport.is_some()
            })
            .unwrap();
        let pos = s.map().entries[0][1];
        assert!(s.apply(0, Order::Buy { card, pos }));
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        s.remaining[0].fill(0);
        s.remaining[0][card] = 1;
        s.bot(0);
        assert!(matches!(s.units[0].orders.first(), Some(Action::Fast(_))));
        assert_eq!(s.deliveries[0].movement, Travel::Fast);
    }
}

#[test]
fn cpu_opening_and_orders_depend_on_cards_not_deck_or_division_identity() {
    let mut a = State::default();
    let mut b = a.clone();
    // Change only the metadata inside this fixture. The AI must examine
    // the cards even when the roster label points to another archetype.
    b.decks[0].id = "custom".to_owned();
    b.decks[0].name = "No hints".to_owned();
    b.decks[0].division = catalog().starters[3].division;
    for s in [&mut a, &mut b] {
        s.bot(0);
        assert!(s.apply(1, Order::Ready));
        s.bot(0);
    }
    let orders = |s: &State| {
        s.units
            .iter()
            .map(|u| (u.kind, u.pos, u.orders.clone()))
            .collect::<Vec<_>>()
    };
    assert!(orders(&a) == orders(&b));
    assert_eq!(a.deliveries, b.deliveries);
}

fn tactical_fixture(kinds: &[&str]) -> State {
    let mut s = playing();
    s.credits.fill(0);
    for (i, &name) in kinds.iter().enumerate() {
        let kind = kind(name);
        s.units.push(Unit {
            id: i as u32 + 1,
            kind,
            hp: 5.,
            morale: 100.,
            pos: s.map().entries[0][1],
            supply_points: catalog().units[kind].supply_capacity,
            ammo: catalog().units[kind]
                .weapons
                .iter()
                .map(|w| w.ammo)
                .collect(),
            ..Default::default()
        });
    }
    s.next_id = s.units.len() as u32 + 1;
    s
}

#[test]
fn cpu_infantry_rush_to_a_known_wreck_when_exposed() {
    let mut s = tactical_fixture(&["sdf_trooper", "sdf_bastion_mbt"]);
    s.tick = 7 * HZ;
    s.units[0].pos = [-2200., 0.];
    s.units[0].hp = s.units[0].data().hp;
    s.units[1].pos = [-2050., 0.];
    s.units[1].team = 1;
    s.units[1].owner = 1;
    s.units[1].ammo.fill(0);
    s.units[0].return_fire = true;
    s.wrecks.push(Wreck {
        id: 3,
        kind: kind("sdf_bastion_mbt"),
        pos: [-2225., 0.],
        seen: [false, true],
        ..Default::default()
    });
    assert!(s.visible(&s.units[1]));
    assert_eq!(s.units[0].concealment_delay(&s), None);
    let mut unseen = s.clone();
    let mut empty = s.clone();
    empty.wrecks.clear();
    unseen.bot(0);
    empty.bot(0);
    assert_eq!(unseen.units[0].orders, empty.units[0].orders);
    s.wrecks[0].seen[0] = true;
    let mut marching = s.clone();
    let march = Action::Move([-1900., 0.]);
    assert!(order(&mut marching, 1, march));
    marching.units[0].target = Some(2);
    marching.bot(0);
    s.bot(0);
    let Some(&Action::Fast(p)) = s.units[0].orders.first() else {
        panic!("expected a dash to cover, got {:?}", s.units[0].orders);
    };
    assert!(s.wreck_cover(p));
    assert_eq!(marching.units[0].orders, [Action::Fast(p), march]);
    advance(&mut s, 7 * HZ);
    assert_eq!(s.units[0].pos, p);
    // The squad has arrived on the exposed side. Keep its order position
    // while the soldiers finish moving around the hull.
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    advance(&mut s, 7 * HZ);
    assert!(
        s.units[0]
            .shelter
            .iter()
            .any(|m| m.cover == Some(CoverKind::Wreck))
    );
    assert_eq!(s.units[0].concealment_delay(&s), Some(0));
    s.bot(0);
    assert!(s.units[0].orders.is_empty(), "hold while exposed");
    s.wrecks.clear();
    s.bot(0);
    assert!(!s.units[0].orders.is_empty(), "the shelter is gone");
}

#[test]
fn cpu_flag_guard_uses_a_nearby_wreck_without_waiting_for_contact() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    s.tick = 7 * HZ;
    s.units[0].pos = [0., 0.];
    s.units[0].hp = s.units[0].data().hp;
    s.buildings.fill(0.);
    s.wrecks.push(Wreck {
        id: 2,
        kind: kind("sdf_bastion_mbt"),
        pos: [20., 0.],
        seen: [true, false],
        ..Default::default()
    });
    s.bot(0);
    assert!(s.units[0].path.last().is_some_and(|&p| s.wreck_cover(p)));
}

#[test]
fn cpu_screens_suppressed_units_from_a_visible_firing_lane() {
    for (kind, rounds) in [("sdf_trooper", 1), ("sdf_behemoth", 3)] {
        let mut s = tactical_fixture(&[kind, "sdf_bastion_mbt"]);
        s.units[0].pos = [-2200., 0.];
        s.units[0].heading = PI / 2.;
        s.units[0].morale = Unit::SUPPRESSED_MORALE;
        s.units[1].pos = [-2200., 60.];
        s.units[1].team = 1;
        s.units[1].owner = 1;
        assert!(s.visible(&s.units[1]));
        s.bot(0);
        assert_eq!(s.canisters.len(), rounds);
        assert!(s.units[0].orders.is_empty());
        advance(&mut s, HZ);
        assert!(!s.clear_sight(s.units[1].pos, s.units[0].pos));
    }
}

#[test]
fn cpu_saves_smoke_when_a_spotter_sees_through_a_different_lane() {
    let mut s = spotted_across_a_street("sdf_bastion_mbt");
    s.credits.fill(0);
    s.units[0].morale = Unit::SUPPRESSED_MORALE;
    assert!(!s.clear_sight(s.units[1].pos, s.units[0].pos));
    s.bot(0);
    assert!(!s.units[0].smoke_spent);
}

#[test]
fn cpu_reacts_between_plans_without_losing_the_retreat_order() {
    let mut s = tactical_fixture(&["sdf_bastion_mbt", "sdf_bastion_mbt"]);
    s.units[0].pos = [-8000., 0.];
    s.units[1].pos = [-8000., 60.];
    s.units[1].team = 1;
    s.units[1].owner = 1;
    let retreat = Action::Reverse([-8000., -100.]);
    assert!(order(&mut s, 1, retreat));
    s.units[0].hp = s.units[0].data().hp;
    s.tick = HZ;
    s.think(0, 2);
    assert!(s.canisters.is_empty());
    s.units[0].hp *= 0.3;
    s.tick += HZ;
    s.think(0, 2);
    assert_eq!(s.canisters.len(), 3);
    assert_eq!(s.units[0].orders, [retreat]);
}

#[test]
fn cpu_tank_takes_a_clear_shot_at_a_commander_then_resumes_its_advance() {
    let mut s = tactical_fixture(&["sdf_bastion_mbt", "sdf_command_rover"]);
    s.units[0].hp = s.units[0].data().hp;
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2200., 60.];
    s.units[1].owner = 1;
    s.units[1].team = 1;
    let march = Action::Move(s.map().zones[5].pos);
    assert!(order(&mut s, 1, march));
    s.bot(0);
    assert_eq!(s.units[0].orders, [Action::Attack(2), march]);
    s.units[1].pos = s.map().entries[1][0];
    s.step();
    assert_eq!(s.units[0].orders, [march]);
}

#[test]
fn cpu_armour_uses_a_short_clear_step_for_an_allied_spot() {
    let mut s = spotted_near_a_corner();
    s.credits.fill(0);
    s.units[0].stop();
    let start = s.units[0].pos;
    s.bot(0);
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[0].pos, start);
    assert!(s.units[0].heading.sin() > 0.8);
    advance(&mut s, 4 * HZ);
    assert!(distance(start, s.units[0].pos) <= 4.);
    assert!(s.clear_sight(s.units[0].pos, s.units[1].pos));
}

#[test]
fn cpu_mortar_screens_a_pinned_squad_once_when_grenades_are_spent() {
    let mut s = tactical_fixture(&[
        "sdf_mortar_team",
        "sdf_trooper",
        "sdf_bastion_mbt",
        "sdf_mortar_team",
    ]);
    s.units[0].pos = [-2200., -1200.];
    s.units[1].pos = [-2200., 0.];
    s.units[1].morale = Unit::SUPPRESSED_MORALE;
    s.units[1].smoke_spent = true;
    s.units[2].team = 1;
    s.units[2].owner = 1;
    s.units[2].pos = [-2200., 60.];
    s.units[2].return_fire = true;
    s.units[3].pos = [-2300., -1200.];
    for i in [0, 3] {
        s.units[i].timers = vec![0.; s.units[i].ammo.len()];
    }
    s.bot(0);
    let missions = |s: &State| {
        s.units
            .iter()
            .filter(|u| matches!(u.orders.first(), Some(Action::SmokeShell(_))))
            .count()
    };
    assert_eq!(missions(&s), 1);
    s.bot(0);
    assert_eq!(missions(&s), 1);
    advance(&mut s, 10 * HZ);
    assert_eq!(s.smoke.len(), 1);
    assert!(!s.clear_sight(s.units[1].pos, s.units[2].pos));
}

#[test]
fn cpu_guns_prefer_a_guided_group_and_hold_fire_when_friendlies_close() {
    let mut s = tactical_fixture(&[
        "sdf_tremor_cannon",
        "sdf_scout_walker",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    s.units[0].pos = [-2200., -5000.];
    s.units[1].hp = s.units[1].data().hp;
    s.units[1].pos = [-2200., 0.];
    for (u, y) in s.units[2..].iter_mut().zip([-120., 120., 126.]) {
        u.pos = [-2200., y];
        u.team = 1;
        u.owner = 1;
    }
    assert!(s.units[2..].iter().all(|u| s.visible(u)));
    s.bot(0);
    let Some(Action::AttackGround(aim)) = s.units[0].orders.first() else {
        panic!("expected a barrage")
    };
    assert!([s.units[3].pos, s.units[4].pos].contains(aim));
    s.units[1].pos = [-2200., 110.];
    s.units[2].pos = [-2200., 130.];
    s.bot(0);
    assert!(s.units[0].return_fire);
    assert!(!matches!(
        s.units[0].orders.first(),
        Some(Action::AttackGround(_))
    ));
    s.units[1].pos = [-2200., 0.];
    s.bot(0);
    assert!(!s.units[0].return_fire);
}

#[test]
fn cpu_sends_aa_with_armour_even_when_another_flag_is_nearer() {
    let mut s = tactical_fixture(&["sdf_behemoth", "sdf_cloudguard"]);
    let target = s.map().zones[6].pos;
    s.units[0].path.push(target);
    s.bot(0);
    let escort = s.units[1].path.last().unwrap();
    assert!(distance(*escort, target) < 1500.);
}

#[test]
fn cpu_combat_helicopter_defends_a_threatened_friendly_flag() {
    let mut s = tactical_fixture(&["sdf_falcon_gunship_at"]);
    s.zones[6].owner = Some(0);
    s.zones[6].capturing = Some(1);
    s.bot(0);
    let z = &s.map().zones[6];
    assert!(inside(*s.units[0].path.last().unwrap(), z.pos, z.size));
}

#[test]
fn cpu_artillery_targets_spotted_aa_and_planes_avoid_it_until_cleared() {
    let mut s = tactical_fixture(&[
        "sdf_barrage_launcher",
        "sdf_nova_fighter_strike",
        "vanguard_zenith",
    ]);
    let p = s.map().zones[5].pos;
    s.units[0].pos = [p[0] - 9000., p[1]];
    s.units[1].pos = [p[0] - 500., p[1]];
    s.units[2].team = 1;
    s.units[2].owner = 1;
    s.units[2].pos = p;
    // This AA battery has just fired at the incoming fighter.
    s.units[2].shot = Some((0, s.units[1].pos));
    s.units[2].plane_launch = Some((0, s.units[1].id));
    assert!(s.visible(&s.units[2]));
    s.bot(0);
    assert_eq!(s.units[0].orders.first(), Some(&Action::AttackGround(p)));
    assert!(
        s.units[1].evacuating()
            || s.units[1]
                .path
                .last()
                .is_some_and(|q| distance(p, *q) > 4300.)
    );
}

#[test]
fn cpu_keeps_driving_inside_a_quiet_flag_until_the_drop_point() {
    let mut s = squad();
    let z = &maps::get(s.map_id).zones[4];
    for u in &mut s.units {
        u.pos = [z.pos[0] - 2000., z.pos[1]];
    }
    let carrier = s.units[0].id;
    s.credits[0] = 0;
    assert!(order(&mut s, carrier, Action::Fast(z.pos)));
    s.bot(0);
    assert_eq!(s.units[1].mounted, Some(carrier));
}

#[test]
fn cpu_artillery_spotters_search_contested_flags_without_knowing_enemy_positions() {
    let mut s = tactical_fixture(&["sdf_scout_walker"]);
    s.decks[0] = catalog().starters[2].clone();
    let z = &maps::get(s.map_id).zones[5];
    s.units[0].pos = z.pos;
    s.zones[5].contested = true;
    s.bot(0);
    let p = *s.units[0].path.last().expect("scout should search");
    assert!(inside(p, z.pos, z.size) && distance(p, z.pos) > 1000.);
    s.units[0].pos = p;
    s.units[0].path.clear();
    s.units[0].orders.clear();
    s.bot(0);
    assert_ne!(s.units[0].path.last(), Some(&p));
    assert!(!s.units[0].path.is_empty());
}

#[test]
fn cpu_protects_a_winning_position_when_another_trip_cannot_help() {
    let mut s = tactical_fixture(&["sdf_command_rover"]);
    s.units[0].card = s.decks[0]
        .cards
        .iter()
        .position(|c| c.unit == s.units[0].kind)
        .unwrap();
    s.units[0].hp = s.units[0].data().hp;
    s.units[0].pos = s.map().zones[0].pos;
    s.tick = s.regulation() - INCOME_TICKS;
    s.scores = [2200, 2000];
    s.zones[0].owner = Some(0);
    s.zones[5].owner = Some(1);
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.scores = [2000, 2200];
    s.bot(0);
    assert!(!s.units[0].orders.is_empty());
}

#[test]
fn cpu_recalls_damaged_armour_and_waits_for_repairs_before_returning() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    let gate = s.map().entries[0][1];
    s.units[0].hp = s.units[0].data().hp * 0.2;
    s.units[0].pos = [gate[0] + 1800., gate[1]];
    s.tick = INCOME_TICKS;
    s.bot(0);
    assert_eq!(s.units[0].orders.first(), Some(&Action::Fast(gate)));
    s.units[0].pos = gate;
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.units[0].hp = s.units[0].data().hp * 0.5;
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.units[0].hp = s.units[0].data().hp;
    s.bot(0);
    assert!(!s.units[0].orders.is_empty());
}

#[test]
fn cpu_groups_nearby_units_and_keeps_their_shared_destination() {
    let mut s = tactical_fixture(&[
        "sdf_scout_walker",
        "sdf_bastion_mbt_hunter",
        "sdf_cloudguard",
    ]);
    for u in &mut s.units {
        u.hp = u.data().hp;
    }
    s.tick = 3 * INCOME_TICKS;
    s.bot(0);
    let dest = |s: &State| {
        s.units
            .iter()
            .map(|u| {
                let p = u.path.last().unwrap();
                s.map()
                    .zones
                    .iter()
                    .position(|z| inside(*p, z.pos, z.size))
                    .unwrap()
            })
            .collect::<Vec<_>>()
    };
    let goals = dest(&s);
    assert!(goals.iter().all(|j| *j == goals[0]));
    s.tick += 420;
    s.bot(0);
    assert_eq!(dest(&s), goals);
}

#[test]
fn cpu_keeps_a_credit_reserve_then_releases_it_for_an_emergency() {
    let mut s = playing();
    s.tick = 5 * INCOME_TICKS;
    s.credits[0] = 100;
    s.scores = [500, 100];
    for j in [0, 2, 4, 5] {
        s.zones[j].owner = Some(0);
    }
    for (i, c) in s.decks[0].cards.iter().enumerate() {
        if catalog().units[c.unit].commander {
            s.remaining[0][i] = 0;
        }
    }
    s.bot(0);
    assert!(s.inbound().next().is_none());
    s.zones[5].capturing = Some(1);
    s.bot(0);
    assert_eq!(s.inbound().next().unwrap().pos, s.map().zones[5].pos);
}

#[test]
fn assembling_group_waits_but_releases_stragglers_after_the_deadline() {
    let mut s = tactical_fixture(&["sdf_scout_walker", "sdf_bastion_mbt_hunter"]);
    for u in &mut s.units {
        u.hp = u.data().hp;
    }
    s.units[1].pos[0] += 2000.;
    s.tick = 3 * INCOME_TICKS;
    s.bot(0);
    assert!(s.units.iter().any(|u| u.orders.is_empty()));
    assert!(
        s.units
            .iter()
            .any(|u| matches!(u.orders.first(), Some(Action::Fast(_))))
    );
    s.tick += INCOME_TICKS;
    s.bot(0);
    assert!(
        s.units
            .iter()
            .all(|u| matches!(u.orders.first(), Some(Action::Move(_))))
    );
    assert_eq!(s.for_seat(1).bot_memory, BotMemory::default());
    assert_eq!(s.for_seat(0).bot_memory, BotMemory::default());
}

#[test]
fn veteran_recovers_above_the_firing_threshold_sooner() {
    let mut s = tactical_fixture(&["sdf_bastion_mbt", "sdf_bastion_mbt"]);
    for unit in &mut s.units {
        unit.morale = 17.9;
        assert!(unit.suppressed());
    }
    s.units[1].veterancy = 1;
    advance(&mut s, HZ);
    assert!(s.units[0].suppressed());
    assert!(!s.units[1].suppressed());
    advance(&mut s, HZ);
    assert!(!s.units[0].suppressed());
}

#[test]
fn suppressed_cpu_unit_waits_for_morale_before_it_rejoins() {
    let mut s = tactical_fixture(&["sdf_scout_walker"]);
    s.units[0].hp = s.units[0].data().hp;
    s.units[0].morale = 20.;
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.units[0].morale = 25.;
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.units[0].morale = 60.;
    s.bot(0);
    assert!(!s.units[0].orders.is_empty());
}

#[test]
fn plane_eyes_pick_up_nearby_ground_contacts_and_distant_air_contacts() {
    for (idx, plane) in catalog()
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.category == "AIR")
    {
        let mut s = aa_match("sdf_nova_fighter_strike", "vanguard_hunter_tank", [20., 0.]);
        s.units[0].kind = idx;
        assert_eq!(plane.ground_sight(), Some(1000.));
        assert!(s.visible(&s.units[1]));
        s.units[1].pos = [1001., 0.];
        s.units[1].shot = Some((0, s.units[0].pos));
        assert!(!s.visible(&s.units[1]));
        s.units[1].shot = None;
        s.units[1].pos = [20., 0.];
        s.units[1].kind = kind("vanguard_raven_hunter");
        assert!(s.visible(&s.units[1]));
        s.units[1].kind = kind("vanguard_star_fighter");
        assert!(s.visible(&s.units[1]));
        s.units[1].kind = kind("vanguard_hunter_tank");
        let mut scout = s.units[0].clone();
        scout.id = 3;
        scout.kind = kind("sdf_falcon_gunship_at");
        s.units[1].pos = [1001., 0.];
        scout.pos = s.units[1].pos;
        s.units.push(scout);
        assert!(s.visible(&s.units[1]));
        s.units[2].hp = 0.;
        assert!(!s.visible(&s.units[1]));
    }
}

#[test]
fn overhead_cover_conceals_aa_launches_ground_impacts_and_field_works() {
    let mut s = aa_match("sdf_manpads", "vanguard_star_fighter", [-3062., 839.]);
    let woods = [-3576., 812.];
    s.units[0].pos = woods;
    s.dig_in(0);
    let wall = s.units[0].building.unwrap();
    s.units[1].owner = 1;
    s.units[0].plane_launch = Some((s.tick, s.units[1].id));
    s.units[0].shot = Some((s.tick, s.units[1].pos));
    assert_eq!(s.for_seat(1).units.len(), 1);
    assert_eq!(s.for_seat(1).buildings[wall], 0.);
    assert!(s.observe_impacts(None, woods)[1].is_none());
    assert!(!s.may_order(&s.units[1], Action::AttackBuilding(wall)));
    s.units[1].kind = kind("sdf_falcon_gunship_at");
    assert!(!s.may_order(&s.units[1], Action::AttackBuilding(wall)));
    s.units[1].pos = [woods[0] + 75., woods[1]];
    assert!(s.for_seat(1).buildings[wall] > 0.);
    assert!(s.observe_impacts(None, woods)[1].is_some());
    assert!(s.may_order(&s.units[1], Action::AttackBuilding(wall)));
    s.units[1].orders.push(Action::AttackBuilding(wall));
    s.units[1].path.push(woods);
    s.units[1].pos = [-3062., 839.];
    let view = s.for_seat(1);
    assert!(view.units[0].orders.is_empty() && view.units[0].path.is_empty());
}

#[test]
fn overhead_spotting_keeps_an_unseen_garrison_private_until_a_squad_approaches() {
    let mut s = aa_match("sdf_trooper", "sdf_falcon_gunship_at", [0., 0.]);
    let pos = s.building(8).unwrap().pos;
    s.units[0].pos = pos;
    s.units[0].building = Some(8);
    s.units[1].pos = [pos[0] + 250., pos[1]];
    let mut scout = s.units[1].clone();
    scout.id = 3;
    scout.kind = kind("vanguard_infantry");
    scout.pos = [pos[0] + 1900., pos[1]];
    s.units.push(scout);
    assert!(!s.visible(&s.units[0]));
    assert!(s.may_order(&s.units[2], Action::Garrison(8)));
    s.units[2].pos = [pos[0] + 15., pos[1]];
    assert!(s.visible(&s.units[0]));
    assert!(!s.may_order(&s.units[2], Action::Garrison(8)));
}

#[test]
fn a_short_roof_shadow_conceals_infantry_from_flight_without_blocking_their_aim() {
    for aircraft in ["sdf_falcon_gunship_at", "vanguard_star_fighter"] {
        let mut s = aa_match("sdf_manpads", aircraft, [0., 0.]);
        let site = s.building(0).unwrap();
        let [x, z] = site.pos;
        s.units[1].pos = [x + 255., z];
        s.units[0].pos = [x - site.size[0] / 2. - 2., z];
        assert!(!s.visible(&s.units[0]));
        assert!(s.visible(&s.units[1]));
        assert!(s.engage(0, Some(Action::Attack(2))));
        s.units[0].pos[0] -= 26.;
        assert!(s.visible(&s.units[0]));
    }
}

#[test]
fn overhead_spotting_can_be_supplied_by_a_ground_scout() {
    let mut s = aa_match(
        "sdf_falcon_gunship_at",
        "vanguard_hunter_tank",
        [-3576., 812.],
    );
    s.units[0].pos = [-3062., 839.];
    assert!(!s.visible(&s.units[1]));
    assert!(!s.engage(0, Some(Action::Attack(2))));
    let mut scout = s.units[0].clone();
    scout.kind = kind("sdf_trooper");
    scout.id = 3;
    s.units.push(scout);
    assert!(s.visible(&s.units[1]));
    assert!(s.engage(0, Some(Action::Attack(2))));
    s.units[2].hp = 0.;
    assert!(!s.engage(0, Some(Action::Attack(2))));
    assert_eq!(s.for_seat(0).units[0].target, None);
}

#[test]
fn plane_eyes_reveal_only_the_battery_that_actually_fired_for_three_seconds() {
    let mut s = aa_match("sdf_horizon", "vanguard_star_fighter", [3600., 0.]);
    let mut other = s.units[0].clone();
    other.id = 3;
    other.pos = [2400., 0.];
    s.units.push(other);
    s.enable_combat_feedback();
    s.units[1].hp = 1000.;
    for _ in 0..10 * HZ {
        assert_eq!(s.for_seat(1).units.len(), 1, "revealed during aim");
        s.tick += 1;
        s.engage(0, None);
        if s.units[0].shot.is_some() {
            break;
        }
    }
    assert!(s.units[0].shot.is_some());
    let known = |s: &State| {
        s.for_seat(1)
            .units
            .into_iter()
            .map(|u| u.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(known(&s), [1, 2]);
    assert_eq!(
        s.for_seat(1).combat.last().unwrap().source.unwrap().unit.id,
        1
    );
    s.units[0].target = None;
    s.tick += 3 * HZ - 1;
    assert_eq!(known(&s), [1, 2]);
    s.tick += 1;
    assert_eq!(known(&s), [2]);
}

#[test]
fn plane_eyes_do_not_pick_up_a_launch_at_a_helicopter() {
    let mut s = aa_match("sdf_manpads", "vanguard_raven_hunter", [750., 0.]);
    let mut plane = s.units[1].clone();
    plane.id = 3;
    plane.kind = kind("vanguard_star_fighter");
    plane.pos = [1200., 0.];
    s.units.push(plane);
    for _ in 0..HZ {
        s.tick += 1;
        s.engage(0, None);
    }
    assert!(s.units[0].shot.is_some());
    s.units[1].pos = [10000., 0.];
    assert!(!s.visible(&s.units[0]));
}

#[test]
fn fire_control_only_discloses_visible_locks_and_owner_reload() {
    let mut s = aa_match("sdf_manpads", "vanguard_talon_interceptor", [300., 0.]);
    s.units[1].owner = 1;
    s.units[0].target = Some(2);
    s.units[0].aim = HZ;
    s.units[0].timers = vec![0.75];
    let own = s.for_seat(0);
    assert_eq!(own.units[0].target, Some(2));
    assert_eq!(own.units[0].aim, HZ);
    assert_eq!(own.units[0].timers, vec![0.75]);
    s.units[0].owner = 2;
    let ally = s.for_seat(0);
    assert!(ally.units[0].target.is_none() && ally.units[0].timers.is_empty());
    assert_eq!(ally.units[0].aim, 0);
    s.units[0].owner = 0;
    s.units[1].pos = [20_000., 20_000.];
    let lost = s.for_seat(0);
    assert_eq!(lost.units.len(), 1);
    assert!(lost.units[0].target.is_none());
    assert_eq!(lost.units[0].aim, 0);
    assert_eq!(lost.units[0].timers, vec![0.75]);
}

#[test]
fn queued_drop_from_passenger_drives_fast_after_pickup_and_unloads() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2130., 0.];
    let goal = [-1800., 0.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    assert!(s.command(0, &[2], Action::UnloadAt(goal), true));
    assert_eq!(
        s.units[0].orders,
        [Action::Pickup(2), Action::UnloadAt(goal)]
    );
    board_within(&mut s, 1, 8);
    advance(&mut s, 17 * HZ);
    assert_eq!(s.units[1].mounted, None);
    assert!(distance(s.units[1].pos, goal) < 30.);
}

#[test]
fn mixed_boarding_prefers_the_shorter_drive_around_an_obstacle() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_transport_truck", "sdf_trooper"]);
    let blocked = [-864.44, -800.];
    let clear = [-735.56, -932.];
    let squad = [-735.56, -800.];
    s.units[0].pos = blocked;
    s.units[1].pos = clear;
    s.units[1].heading = PI / 2.;
    s.units[2].pos = squad;
    assert!(distance(blocked, squad) < distance(clear, squad));
    assert!(!s.map().segment_open(blocked, squad));
    assert!(s.map().segment_open(clear, squad));
    assert_eq!(s.command_count(0, &[1, 2, 3], Action::Mount(1), false), 1);
    assert_eq!(s.units[2].orders, [Action::Mount(2)]);
    assert!(s.units[0].orders.is_empty());
    assert_eq!(s.units[1].orders, [Action::Pickup(3)]);
    advance(&mut s, 15 * HZ);
    assert_eq!(s.units[2].mounted, Some(2));
}

#[test]
fn queued_mixed_boarding_measures_the_route_to_the_squads_waypoint() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-4600., -3400.];
    s.units[1].pos = [-1400., 0.];
    s.units[2].pos = s.units[0].pos;
    // Truck 1 is closer to both the squad and its destination, but must
    // detour to a crossing. Truck 2 has a shorter drive on the far bank.
    let waypoint = Action::Move([-1400., -3400.]);
    assert!(order(&mut s, 3, waypoint));
    assert_eq!(s.command_count(0, &[1, 2, 3], Action::Mount(1), true), 1);
    assert_eq!(s.units[2].orders, [waypoint, Action::Mount(2)]);
    assert!(s.units[0].orders.is_empty());
    assert_eq!(s.units[1].orders, [Action::Pickup(3)]);
    assert!(s.units[1].path.is_empty());
}

#[test]
fn boarding_visits_the_squad_with_the_shorter_route_first() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper", "sdf_trooper"]);
    s.units[0].pos = [-864.44, -800.];
    s.units[1].pos = [-735.56, -800.];
    s.units[2].pos = [-827.14, -932.];
    assert!(order(&mut s, 2, Action::Mount(1)));
    assert_eq!(s.units[0].orders, [Action::Pickup(2)]);
    assert!(order(&mut s, 3, Action::Mount(1)));
    assert_eq!(s.units[0].orders, [Action::Pickup(3)]);
    assert_eq!(s.units[0].path.last(), Some(&s.units[2].pos));
}

#[test]
fn mixed_boarding_sends_both_trucks_even_when_one_can_collect_both_squads() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_transport_truck",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-1900., 0.];
    s.units[1].heading = PI;
    s.units[2].pos = [-2150., 0.];
    s.units[3].pos = [-2100., 0.];

    assert_eq!(
        s.command_count(0, &[1, 2, 3, 4], Action::Mount(1), false),
        2
    );
    assert_eq!(s.units[0].orders, [Action::Pickup(3)]);
    assert_eq!(s.units[1].orders, [Action::Pickup(4)]);
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[2].mounted, Some(1));
    assert_eq!(s.units[3].mounted, Some(2));
}

#[test]
fn mixed_boarding_avoids_crossing_even_when_both_trucks_prefer_the_same_squad() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_transport_truck",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    s.units[0].pos = [-8000., 0.];
    s.units[1].pos = [-7700., 0.];
    s.units[2].pos = [-8150., 60.];
    s.units[3].pos = [-7930., 50.];

    // Taking the shortest pair (1, 4) sends truck 2 across truck 1's path.
    for ids in [[4, 3, 2, 1], [1, 2, 3, 4]] {
        let mut game = s.clone();
        assert_eq!(game.command_count(0, &ids, Action::Mount(1), false), 2);
        assert_eq!(game.units[0].orders, [Action::Pickup(3)]);
        assert_eq!(game.units[1].orders, [Action::Pickup(4)]);
    }
}

#[test]
fn mixed_boarding_pairs_nearby_squads_again_on_the_second_round() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_transport_truck",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    for (unit, x) in s
        .units
        .iter_mut()
        .zip([-2200., -1900., -2100., -2150., -2000., -1950.])
    {
        unit.pos = [x, 0.];
    }
    assert_eq!(
        s.command_count(0, &[1, 2, 3, 4, 5, 6], Action::Mount(2), false),
        4
    );
    assert_eq!(s.units[0].orders, [Action::Pickup(4)]);
    assert_eq!(s.units[1].orders, [Action::Pickup(6)]);
    for (unit, truck) in s.units[2..].iter().zip([1, 1, 2, 2]) {
        assert_eq!(unit.orders, [Action::Mount(truck)]);
    }
}

#[test]
fn mixed_boarding_leaves_the_ground_transport_for_the_gun() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_grav_lander",
        "sdf_trooper",
        "sdf_field_gun_bombast",
    ]);
    s.units[1].pos = [-1900., 0.];
    assert_eq!(
        s.command_count(0, &[1, 2, 3, 4], Action::Mount(1), false),
        2
    );
    assert_eq!(s.units[2].orders, [Action::Mount(2)]);
    assert_eq!(s.units[3].orders, [Action::Mount(1)]);
}

#[test]
fn queued_mixed_boarding_uses_a_partly_loaded_truck_before_reusing_an_empty_one() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_transport_truck",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    let truck = [-1900., 0.];
    s.units[1].pos = truck;
    for passenger in &mut s.units[4..] {
        passenger.mounted = Some(2);
        passenger.pos = truck;
    }
    let waypoint = Action::Move([-2100., 0.]);
    assert!(order(&mut s, 4, waypoint));
    assert_eq!(s.command_count(0, &[1, 2, 3, 4], Action::Mount(1), true), 2);
    assert_eq!(s.units[2].orders, [Action::Mount(1)]);
    assert_eq!(s.units[3].orders, [waypoint, Action::Mount(2)]);
}

#[test]
fn mixed_boarding_reserves_the_nearest_seats_without_overbooking() {
    let mut s = tactical_fixture(&[
        "sdf_centurion_apc",
        "sdf_transport_truck",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
        "sdf_trooper",
    ]);
    for (i, u) in s.units.iter_mut().enumerate() {
        u.pos = [if i == 1 || i == 2 { -2000. } else { -2200. }, 0.];
    }
    s.units[1].heading = PI;
    assert_eq!(
        s.command_count(0, &[1, 2, 3, 4, 5, 6, 7, 8], Action::Mount(1), false),
        5
    );
    assert_eq!(s.units[2].orders, [Action::Mount(2)]);
    assert_eq!(s.units[3].orders, [Action::Mount(1)]);
    advance(&mut s, 15 * HZ);
    assert_eq!([s.passengers(1), s.passengers(2)], [2, 3]);
}

#[test]
fn ground_fire_spends_ammunition_without_a_contact_or_lock() {
    let mut s = tactical_fixture(&["sdf_barrage_launcher"]);
    let target = [-2200., 0.];
    s.units[0].pos = [-5200., 0.];
    s.units[0].timers = vec![0.; s.units[0].ammo.len()];
    let ammo = s.units[0].ammo.clone();
    assert!(order(&mut s, 1, Action::AttackGround(target)));
    advance(&mut s, 8 * HZ);
    assert_ne!(s.units[0].ammo, ammo);
    assert_eq!(s.units[0].orders, [Action::AttackGround(target)]);
    assert!(order(&mut s, 1, Action::Stop));
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn automatic_fire_does_not_rotate_a_wall_under_construction() {
    let mut s = aa_match("sdf_trooper", "vanguard_command_squad", [-2195., 0.]);
    s.units[1].timers.fill(10.); // Keep immediate return fire out of this timing check.
    s.units[0].pos = [-2200., 0.];
    assert!(order(&mut s, 1, Action::DigIn));
    assert!(order(&mut s, 1, Action::FaceDefense(1.25)));
    advance(&mut s, HZ);
    assert!(s.units[0].shot.is_some());
    assert_eq!(s.units[0].defense_heading, Some(1.25));
    assert!(s.units[0].heading.abs() < 1e-5);
    assert_eq!(s.units[0].elapsed, HZ);
}

#[test]
fn rotating_a_wall_keeps_construction_progress_and_hides_it_outside_sight() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    assert!(order(&mut s, 1, Action::DigIn));
    advance(&mut s, HZ);
    assert!(order(&mut s, 1, Action::FaceDefense(1.25)));
    advance(&mut s, DIG_IN_TICKS - HZ);
    let id = s.units[0].building.unwrap();
    assert_eq!(s.for_seat(0).building(id).unwrap().heading, 1.25);
    let hidden = s.for_seat(1).building(id).unwrap();
    assert_eq!(hidden.hp, 0.);
    assert_ne!(hidden.pos, s.units[0].pos);
    assert!(!s.available_building(id, 1));
}

#[test]
fn starter_supply_cards_can_deploy_their_full_stock() {
    for deck in &catalog().starters {
        let mut s = State::default();
        assert!(s.apply(0, Order::Deck(deck.clone())));
        let pos = s.map().entries[0][1];
        for (card, item) in deck.cards.iter().enumerate() {
            let unit = &catalog().units[item.unit];
            if unit.supply_capacity == 0 {
                continue;
            }
            for _ in 0..item.quantity {
                assert!(
                    s.apply(0, Order::Buy { card, pos }),
                    "{} {}",
                    deck.name,
                    unit.name
                );
            }
            assert_eq!(s.remaining[0][card], 0);
            assert_eq!(
                s.units
                    .iter()
                    .filter(|u| u.kind == item.unit)
                    .map(|u| u.supply_points)
                    .sum::<u32>(),
                if unit.mobile_supply() { 6000 } else { 16000 }
            );
            assert_eq!(
                s.units.iter().filter(|u| u.kind == item.unit).count(),
                item.quantity as usize
            );
        }
    }
}

#[test]
fn stationary_logistics_rearm_friendly_units_but_cannot_repair_themselves() {
    for source in ["support_truck", "support_heli", "support_fob"] {
        let mut s = tactical_fixture(&[source, "sdf_bastion_mbt"]);
        s.units[0].pos = [-2200., 0.];
        s.units[0].hp = 1.;
        s.units[1].pos = [-2200. + s.units[0].data().supply_radius(), 0.];
        s.units[1].ammo.fill(0);
        advance(&mut s, 4 * HZ);
        assert!(s.units[1].ammo[0] > 0);
        assert_eq!(s.units[0].hp, 1.);
    }
}

#[test]
fn deployment_move_respects_front_and_refunds_the_whole_purchase() {
    let mut s = State::default();
    let credits = s.credits[0];
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card: 0, pos }));
    let id = s.units[0].id;
    let goal = [pos[0] + 50., pos[1]];
    assert!(!order(&mut s, id, Action::Reposition([9000., 0.])));
    assert!(order(&mut s, id, Action::Reposition(goal)));
    assert!(s.units.iter().all(|u| u.pos == goal));
    assert!(order(&mut s, id, Action::Sell));
    assert!(s.units.is_empty());
    assert_eq!(s.credits[0], credits);
}

#[test]
fn a_secondary_house_has_a_separate_door_garrison_and_integrity() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    let id = s.map().buildings.len();
    let (pos, _, town) = s.map().roof(id).unwrap();
    assert_eq!(s.building_at(pos), Some(id));
    s.units[0].pos = s.building(id).unwrap().exit(s.map()).unwrap();
    assert!(order(&mut s, 1, Action::Garrison(id)));
    advance(&mut s, 4 * HZ);
    assert_eq!(s.units[0].building, Some(id));
    s.buildings[id] = 0.;
    assert!(s.buildings[town] > 0.);
}

#[test]
fn outlying_facilities_take_squads_and_eject_them_when_destroyed() {
    for name in [
        "Park lodge",
        "Lookout",
        "Dam control room",
        "Pumping hall",
        "Pump house",
        "Goods shed",
        "Freight yard",
        "Gatehouse",
        "Supply warehouse",
    ] {
        let mut s = tactical_fixture(&["sdf_trooper", "sdf_bastion_mbt"]);
        let map = maps::get(s.map_id);
        let site = (0..map.site_count())
            .find(|&id| map.facility_name(id) == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"));
        let door = s.building(site).unwrap().exit(map).unwrap();
        s.units[0].pos = door;
        assert!(order(&mut s, 1, Action::Garrison(site)), "{name}");
        advance(&mut s, 3 * HZ);
        assert_eq!(s.units[0].building, Some(site), "{name}");
        assert_eq!(s.building_at(s.units[0].pos), Some(site), "{name}");
        s.units[1].pos = door;
        s.units[1].timers = vec![0.; s.units[1].ammo.len()];
        s.buildings[site] = 1.;
        assert!(order(&mut s, 2, Action::AttackBuilding(site)));
        advance(&mut s, 12 * HZ);
        assert_eq!(s.buildings[site], 0., "{name}");
        assert_eq!(s.units[0].building, None, "{name}");
        assert!(map.walkable(s.units[0].pos), "{name}");
        assert!(!order(&mut s, 1, Action::Garrison(site)), "{name}");
    }
}

#[test]
fn lobby_switch_moves_only_the_human_and_keeps_decks_through_a_rematch() {
    let mut game = State::default();
    let host = game.decks[0].clone();
    let guest = game.decks[1].clone();
    let other = catalog().starters[2].clone();
    let bot = catalog().starters[6].clone();
    assert!(game.add_guest(0, other.clone()));
    assert!(game.add_cpu(1, bot.clone(), 2));
    assert!(!game.switch_lobby_team(3));
    assert!(!game.switch_lobby_team(13));
    assert!(game.switch_lobby_team(0));
    assert_eq!([0, 1, 2, 3].map(|s| game.team(s)), [1, 1, 0, 1]);
    assert_eq!(game.decks[1], host);
    let second = game.prepare_deployment().unwrap();
    assert_eq!(second, 2);
    assert_eq!(game.decks[0], other);
    assert_eq!(game.cpu[0].deck, guest);
    assert_eq!(game.cpu[1].deck, bot);
    assert_eq!([0, second, 1, 3].map(|s| game.team(s)), [1, 1, 0, 1]);
    for seat in [0, 1, second] {
        assert!(game.apply(seat, Order::Starter));
        assert!(game.apply(seat, Order::Ready));
    }
    assert!(!game.switch_lobby_team(0));
    assert!(game.apply(second, Order::Forfeit));
    for seat in [0, 1, second] {
        assert!(game.apply(seat, Order::Rematch));
    }
    assert_eq!([0, second, 1, 3].map(|s| game.team(s)), [0, 0, 1, 0]);
    assert_eq!(game.decks[0], host);
    assert_eq!(game.for_seat(second).decks[0], guest);
    assert_eq!(game.decks[1], other);
}

#[test]
fn an_empty_team_must_be_filled_and_a_full_team_cannot_take_another_player() {
    let mut game = State::default();
    assert!(game.switch_lobby_team(1));
    assert_eq!([game.team(0), game.team(1)], [0, 0]);
    assert_eq!(game.prepare_deployment(), None);
    assert!(!game.apply(0, Order::Ready));
    for i in 0..5 {
        assert!(game.add_cpu(1, catalog().starters[i].clone(), 2));
    }
    assert!(!game.switch_lobby_team(0));
    assert!(!game.switch_lobby_team(1));
    assert!(!game.add_guest(1, catalog().starters[0].clone()));
    assert_eq!(game.prepare_deployment(), Some(2));
    assert!(game.cpu_opponent);
    assert!(game.cpu[0].human);
    assert_eq!(game.difficulty, 2);
    assert_eq!(game.team(2), 0);
    assert_eq!(game.team(1), 1);
}

#[test]
fn a_full_train_waits_for_dispatch_and_rejects_a_sixth_purchase() {
    let mut s = State::default();
    assert!(s.apply(
        0,
        Order::Setup {
            map: 1,
            difficulty: 1
        }
    ));
    for seat in 0..2 {
        assert!(s.apply(seat, Order::Ready));
    }
    s.zones[0].owner = Some(0);
    let order = Order::Rail(vec![Reinforcement {
        card: 0,
        pos: s.map().zones[6].pos,
        gate: None,
        movement: Travel::Fast,
    }]);
    for _ in 0..5 {
        assert!(s.apply(0, order.clone()));
        s.step();
    }
    assert!(s.deliveries.is_empty());
    assert_eq!(s.trains.len(), 1);
    assert_eq!(s.trains[0].cargo.len(), 5);
    for _ in 0..60 * HZ {
        s.step();
    }
    assert!(s.trains[0].engine.is_none());
    let full = s.clone();
    assert!(!s.apply(0, order));
    assert_eq!(s, full);
    assert!(s.apply(0, Order::SendTrain));
    assert!(s.trains[0].engine.is_some());
    assert_eq!(s.trains[0].depart, Some(s.tick));
}

#[test]
fn smoke_grenade_is_single_use_and_blocks_sight_only_after_landing() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    let a = [-2200., 0.];
    let b = [-2200., 60.];
    s.units[0].pos = a;
    assert!(s.clear_sight(a, b));
    assert!(!order(&mut s, 1, Action::SmokeGrenade(b)));
    let toss = Action::SmokeGrenade([-2200., 30.]);
    assert!(order(&mut s, 1, toss));
    assert!(!order(&mut s, 1, toss));
    assert!(s.clear_sight(a, b));
    advance(&mut s, 2 * HZ);
    assert!(!s.clear_sight(a, b));
    assert!(!s.clear_sight(b, a));
    advance(&mut s, 44 * HZ - 1);
    assert!(!s.clear_sight(a, b));
    s.step();
    assert!(s.clear_sight(a, b));
    assert!(!order(&mut s, 1, toss));
}

#[test]
fn smoke_launchers_follow_the_hull_and_only_a_stationary_truck_rearms_personal_smoke() {
    let mut s = tactical_fixture(&["sdf_bastion_mbt", "sdf_trooper", "support_truck"]);
    let p = s.units[0].pos;
    s.units[0].heading = std::f32::consts::FRAC_PI_2;
    s.units[2].pos = [p[0] + 500., p[1]];
    assert!(!order(&mut s, 2, Action::HullSmoke));
    assert!(!order(&mut s, 1, Action::SmokeGrenade(p)));
    assert!(order(&mut s, 1, Action::HullSmoke));
    assert!(order(&mut s, 2, Action::SmokeGrenade(p)));
    assert_eq!(s.canisters.len(), 4);
    assert!(s.canisters[..3].iter().all(|c| c.pos[1] > p[1]));
    assert!(s.for_seat(1).canisters.is_empty());
    advance(&mut s, 5 * HZ);
    assert_eq!(s.smoke.len(), 4);
    assert!(s.smoke.iter().all(|c| c.end - c.start == 45 * HZ));
    assert!(s.for_seat(1).smoke.is_empty());
    assert!(!order(&mut s, 1, Action::HullSmoke));
    assert!(s.units[1].smoke_spent);
    s.units[2].pos = p;
    advance(&mut s, 4 * HZ - 1);
    assert!(s.units[0].smoke_spent && s.units[1].smoke_spent);
    advance(&mut s, 1);
    assert!(order(&mut s, 1, Action::HullSmoke));
    assert!(order(&mut s, 2, Action::SmokeGrenade(p)));
}

#[test]
fn smoke_cover_hides_contacts_until_expiry_even_after_they_fire() {
    let mut s = tactical_fixture(&["sdf_trooper", "sdf_bastion_mbt"]);
    for (i, u) in s.units.iter_mut().enumerate() {
        u.team = i;
        u.owner = i;
        u.return_fire = true;
        u.pos = [-2200., 60. * i as f32];
    }
    assert_eq!(s.for_seat(0).units.len(), 2);
    assert!(order(&mut s, 1, Action::SmokeGrenade([-2200., 30.])));
    advance(&mut s, HZ);
    s.units[1].shot = Some((s.tick, s.units[0].pos));
    for team in [0, 1] {
        let v = s.for_seat(team);
        assert_eq!(v.units.len(), 1);
        assert_eq!(v.smoke.len(), 1);
        assert!(!s.observes_ground(team, s.units[1 - team].pos));
    }
    advance(&mut s, 45 * HZ - 1);
    assert_eq!(s.for_seat(0).units.len(), 1);
    s.step();
    assert_eq!(s.for_seat(0).units.len(), 2);
}

#[test]
fn artillery_ground_fire_ends_after_one_volley_even_without_a_queued_move() {
    for (gun, shots) in [
        ("sdf_tremor_cannon", 3),
        ("sdf_barrage_launcher", 4),
        ("sdf_mortar_team", 3),
        ("sdf_field_gun_bombast", 3),
        ("sdf_field_gun_heavy_lascannon", 3),
        ("sdf_vortex_missile", 4),
        ("vanguard_ion_battery", 3),
        ("vanguard_plasma_mortar", 3),
    ] {
        let mut s = tactical_fixture(&[gun]);
        s.units[0].pos = [-3200., 0.];
        let stock = s.units[0].ammo.clone();
        s.units[0].timers = vec![0.; stock.len()];
        let range = (s.units[0].data().weapons[0].range * 0.25).max(1000.);
        assert!(order(&mut s, 1, Action::AttackGround([-3200. + range, 0.])));
        // Some launchers refill their magazine on the last shot.
        let mut launches = 0;
        for _ in 0..200 * HZ {
            let previous = s.units[0].shot;
            s.step();
            launches += u32::from(s.units[0].shot != previous);
        }
        assert_eq!(launches, shots, "{gun}");
        assert_eq!(s.units[0].battery.position, Emplacement::Fired, "{gun}");
        assert_eq!(s.units[0].ammo[1..], stock[1..]);
        assert!(s.units[0].orders.is_empty());
    }
}

#[test]
fn artillery_packs_after_a_shot_and_sets_up_after_the_last_move() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
    let start = [-3200., 0.];
    let aim = [-1000., 0.];
    s.units[0].pos = start;
    s.units[0].timers = vec![0.; s.units[0].ammo.len()];
    assert!(order(&mut s, 1, Action::SmokeShell(aim)));
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[0].battery.position, Emplacement::Fired);
    let movement = Action::Move([-3100., 0.]);
    assert!(order(&mut s, 1, movement));
    let pack = s.units[0].pack_ticks();
    advance(&mut s, pack / 2);
    assert!(order(&mut s, 1, Action::Stop));
    assert!(order(&mut s, 1, movement));
    advance(&mut s, pack - pack / 2);
    assert_eq!(s.units[0].pos, start);
    s.step();
    assert_ne!(s.units[0].pos, start);
    advance(&mut s, HZ);
    assert!(order(&mut s, 1, Action::AttackGround(aim)));
    let braking_ticks =
        (s.units[0].drive_speed / (s.units[0].data().braking_mps2 * STEP)).ceil() as u32;
    advance(&mut s, braking_ticks);
    assert_eq!(s.units[0].drive_speed, 0.);
    let setup = s.units[0].setup_ticks();
    advance(&mut s, setup - 1);
    assert_eq!(s.units[0].aim, 0);
    s.step();
    assert_eq!(s.units[0].aim, 1);
}

#[test]
fn artillery_queued_volleys_reset_and_empty_guns_move_on() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
    s.units[0].pos = [-3200., 0.];
    s.units[0].ammo[0] = 4;
    s.units[0].timers = vec![0.; s.units[0].ammo.len()];
    let first = Action::AttackGround([-1000., 0.]);
    let second = Action::AttackGround([-1050., 0.]);
    let next = Action::Move([-3100., 0.]);
    for action in [first, second, next] {
        assert!(s.command(0, &[1], action, true));
    }
    advance(&mut s, 34 * HZ);
    assert_eq!(s.units[0].orders, [second, next]);
    assert_eq!(s.units[0].ammo[0], 1);
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[0].ammo[0], 0);
    assert_eq!(s.units[0].orders, [next]);
    assert!(!order(&mut s, 1, first));
}

fn battery_response_ticks(gun: &Unit, target: Point) -> u32 {
    let aim = gun.data().weapons[0].aim_at(gun.veterancy);
    ((gun.battery_turn_delay(target) + aim) * HZ as f32).ceil() as u32
}

#[test]
fn a_shell_report_targets_the_exact_hidden_launch_but_the_reply_still_scatters() {
    let mut s = tactical_fixture(&["vanguard_light_howitzer", "sdf_tremor_cannon"]);
    let origin = [-7217., 8.];
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = origin;
    s.units[1].team = 1;
    s.units[1].owner = 1;
    for u in &mut s.units {
        u.timers = vec![0.; u.ammo.len()];
    }
    assert!(!s.visible(&s.units[1]));
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    assert!(s.command(1, &[2], Action::AttackGround([-2100., 0.]), false));
    while s.pending_shells.is_empty() {
        assert!(s.tick < 10 * HZ);
        s.step();
    }
    assert_eq!(s.pending_shells.len(), 1);
    assert!(s.units[0].orders.is_empty());
    assert!(s.shell_sightings(0).is_empty());
    let mut blind = s.clone();
    blind.units[0].pos = [9100., 0.];
    advance(&mut blind, 6 * HZ);
    assert!(blind.units[0].orders.is_empty());
    // The gun leaves before the projectile enters friendly sight.
    s.units[1].pos = [-6500., 1100.];
    s.step();
    assert_eq!(s.shell_sightings(0).len(), 1);
    let [Action::AttackGround(p)] = s.units[0].orders[..] else {
        panic!("first sighting failed to trigger counter-battery fire")
    };
    assert_eq!(p, origin);
    assert_eq!(s.for_seat(0).units.len(), 1);
    assert!(s.units[0].battery.automatic);
    let w = &s.units[0].data().weapons[0];
    let spread = s.shell_spread(&s.units[0], 0, origin, true);
    let regular = w
        .artillery
        .unwrap()
        .spread(distance(s.units[0].pos, origin) / w.range, false);
    assert_eq!(s.shell_spread(&s.units[0], 0, origin, false), regular);
    assert!(spread > regular);
    // The reply requires a half-turn and a fresh setup.
    for _ in 0..=battery_response_ticks(&s.units[0], origin) {
        s.step();
        if let Some(round) = s
            .pending_shells
            .iter()
            .find(|r| distance(r.aim, origin) < 100.)
        {
            let miss = distance(round.aim, origin);
            assert!(miss > 0. && miss <= spread);
            return;
        }
    }
    panic!("no counter-battery round near the original launch");
}

#[test]
fn one_infantry_sighting_reports_a_round_flying_away_from_the_battery() {
    let mut s = tactical_fixture(&[
        "vanguard_light_howitzer",
        "sdf_tremor_cannon",
        "vanguard_infantry",
    ]);
    s.units[0].pos = [3000., 0.];
    s.units[0].heading = PI;
    s.units[1].pos = [-7000., 0.];
    s.units[1].team = 1;
    s.units[1].owner = 1;
    s.units[1].heading = PI;
    s.units[2].pos = [-9700., 0.];
    for u in &mut s.units {
        u.timers = vec![0.; u.ammo.len()];
    }
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    assert!(s.command(1, &[2], Action::AttackGround([-9600., 0.]), false));
    let mut alone = s.clone();
    alone.units.pop();
    for _ in 0..15 * HZ {
        s.step();
        alone.step();
        assert!(!s.visible(&s.units[1]));
        assert!(alone.shell_sightings(0).is_empty());
        assert!(alone.units[0].orders.is_empty());
        if !s.shell_sightings(0).is_empty() {
            break;
        }
        assert!(s.units[0].orders.is_empty());
    }
    assert_eq!(s.units[0].orders, [Action::AttackGround([-7000., 0.])]);
    let observer = s.units.pop().unwrap();
    s.step();
    assert!(s.shell_sightings(0).is_empty());
    let gun = &s.units[0];
    let aim = gun.data().weapons[0].aim_at(gun.veterancy);
    assert_eq!(gun.weapons[0].required, (aim * HZ as f32).ceil() as u32);
    assert_eq!(gun.weapons[0].aim, 1);
    assert!(order(&mut s, 1, Action::Stop));
    // A single projectile never reissues its report after cancellation.
    s.units.push(observer);
    advance(&mut s, HZ / 2);
    assert!(!s.shell_sightings(0).is_empty());
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn explicit_tow_uses_one_hitch_and_cancelling_does_not_send_an_empty_truck() {
    let mut s = tactical_fixture(&[
        "sdf_transport_truck",
        "sdf_field_gun_bombast",
        "sdf_skywatch",
    ]);
    for (i, u) in s.units.iter_mut().enumerate() {
        u.pos = [-2200. + 30. * i as f32, 0.];
    }
    let truck = s.units[0].pos;
    let dest = [-1800., 0.];
    assert!(!s.units[1].has_grenade());
    assert!(!s.units[1].can_enter_building());
    assert_eq!(s.command_count(0, &[2, 3], Action::Mount(1), true), 1);
    assert!(s.command(0, &[2], Action::Fast(dest), true));
    assert!(order(&mut s, 2, Action::Stop));
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, truck);
    assert!(s.units[0].orders.is_empty());
    assert!(s.command(0, &[2], Action::Mount(1), true));
    assert!(s.command(0, &[2], Action::Fast(dest), true));
    advance(&mut s, 9 * HZ);
    assert!(s.units[1].hitched());
    assert!(!order(&mut s, 3, Action::Mount(1)));
    advance(&mut s, 40 * HZ);
    assert!(s.units[1].present());
    assert!(distance(s.units[1].pos, dest) < 30.);
}

#[test]
fn cpu_deploys_its_field_gun_and_keeps_the_truck_for_a_relocation() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_field_gun_bombast"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    s.follow_carrier(1, 0);
    s.bot(0);
    assert!(s.units[1].present());
    assert!(s.units[1].battery.counter_battery);
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    assert!(!s.units[0].returning);
}

#[test]
fn fast_move_deploys_an_already_hitched_gun_but_leaves_infantry_on_board_their_truck() {
    for (kind, deploy) in [("sdf_skywatch", true), ("sdf_trooper", false)] {
        let mut s = tactical_fixture(&["sdf_transport_truck", kind]);
        s.units[0].pos = [-2200., 0.];
        s.units[1].mounted = Some(1);
        let goal = [-1800., 0.];
        assert!(order(&mut s, 1, Action::Fast(goal)));
        advance(&mut s, 40 * HZ);
        assert_eq!(s.units[1].present(), deploy);
        assert!(distance(s.units[1].pos, goal) < 30.);
    }
}

#[test]
fn towed_gun_walks_on_queued_move_and_calls_its_truck_on_direct_fast_move() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_field_gun_bombast"]);
    let start = [-2200., 0.];
    let goal = [-1800., 0.];
    s.units[0].pos = start;
    s.units[1].mounted = Some(1);
    assert!(order(&mut s, 1, Action::Unload));
    let from = s.units[1].pos;
    assert!(s.command(0, &[2], Action::Move(goal), true));
    advance(&mut s, 6 * HZ);
    assert!(s.units[1].present());
    assert_ne!(s.units[1].pos, from);
    assert_eq!(s.units[0].pos, start);
    assert!(s.units[0].orders.is_empty());
    assert!(order(&mut s, 2, Action::Fast(goal)));
    assert_eq!(s.units[1].orders, [Action::Mount(1), Action::Fast(goal)]);
    // A gun beside the truck can be inside its steering circle. Budget
    // enough time for the crew to walk the remaining distance to the hitch.
    let gun = &s.units[1];
    let walk = distance(start, gun.pos) / gun.data().field_mps();
    let pickup = (walk / STEP).ceil() as u32 + gun.hitch_ticks();
    advance(&mut s, pickup);
    assert!(s.units[1].hitched());
    advance(&mut s, 40 * HZ);
    assert!(s.units[1].present());
    assert!(distance(s.units[1].pos, goal) < 30.);
}

#[test]
fn a_shift_fast_move_after_a_bombast_volley_hitches_tows_and_deploys() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_field_gun_bombast"]);
    let start = [-2200., 0.];
    s.units[0].pos = start;
    s.units[1].mounted = Some(1);
    s.units[1].pos = start;
    s.units[1].timers = vec![0.];
    assert!(order(&mut s, 1, Action::Unload));
    let from = s.units[1].pos;
    let goal = [-1800., 0.];
    assert!(order(&mut s, 2, Action::AttackGround([-1200., 0.])));
    assert!(s.command(0, &[2], Action::Fast(goal), true));
    let mut towing = false;
    for _ in 0..90 * HZ {
        s.step();
        let [truck, gun] = &s.units[..] else { panic!() };
        if gun.ammo[0] > 12 {
            assert_eq!(gun.pos, from);
            assert_eq!(truck.pos, start);
        }
        if gun.mounted == Some(1) {
            assert_eq!(gun.ammo[0], 12);
            assert!(!gun.present());
            assert!(distance(gun.pos, truck.pos) > 5.);
            if distance(start, truck.pos) > 50. {
                assert!(gun.pos[0] < truck.pos[0]);
                towing = true;
            }
        } else if towing {
            assert!(distance(goal, gun.pos) < 30.);
            assert!(matches!(gun.battery.position, Emplacement::SettingUp(_)));
            let setup = gun.setup_ticks();
            advance(&mut s, setup);
            assert_eq!(s.units[1].battery.position, Emplacement::Ready);
            return;
        }
    }
    panic!("gun never redeployed");
}

#[test]
fn counter_battery_answers_each_gun_once_and_rearms_on_observed_fire() {
    let mut s = tactical_fixture(&[
        "sdf_tremor_cannon",
        "sdf_tremor_cannon",
        "sdf_mortar_team",
        "sdf_scout_walker",
    ]);
    s.units[3].pos = [-2200., 0.];
    s.units[3].return_fire = true;
    let a = [-2200., 100.];
    let b = [-2200., 150.];
    for (i, pos) in [[-2200., -2000.], a, b].into_iter().enumerate() {
        let u = &mut s.units[i];
        u.team = usize::from(i != 0);
        u.owner = u.team;
        u.return_fire = i != 0;
        u.pos = pos;
        u.timers = vec![0.; u.ammo.len()];
        if i != 0 {
            assert!(s.visible(&s.units[i]));
        }
    }
    // Keep both targets inside the same firing sector.
    s.units[0].heading = PI / 2.;
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    for aim in [a, b] {
        advance(&mut s, HZ);
        assert_eq!(s.units[0].orders, [Action::AttackGround(aim)]);
        assert!(order(&mut s, 1, Action::Stop));
    }
    advance(&mut s, HZ);
    assert!(s.units[0].orders.is_empty());
    assert!(s.command(1, &[2], Action::SmokeShell([-100., 100.]), false));
    // The enemy crew may first need to turn from the contact it was tracking.
    for _ in 0..18 * HZ {
        s.step();
        if s.units[1].shot.is_some() {
            break;
        }
    }
    assert!(s.units[1].shot.is_some());
    advance(&mut s, HZ / 2);
    assert_eq!(s.units[0].orders, [Action::AttackGround(a)]);
    let manual = Action::AttackGround([-3200., 0.]);
    assert!(s.command(0, &[1], manual, true));
    assert!(order(&mut s, 1, Action::CounterBattery(false)));
    assert_eq!(s.units[0].orders, [manual]);
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    advance(&mut s, HZ);
    assert_eq!(s.units[0].orders, [manual]);
}

#[test]
fn cpu_keeps_a_counter_barrage_on_the_observed_gun_position_until_allies_close() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon", "sdf_scout_walker", "sdf_mortar_team"]);
    s.units[0].pos = [-2200., -5000.];
    s.units[1].pos = [-2200., 0.];
    let aim = [-2200., 120.];
    s.units[2].pos = aim;
    s.units[2].team = 1;
    s.units[2].owner = 1;
    assert!(s.visible(&s.units[2]));
    s.bot(0);
    assert_eq!(s.units[0].orders, [Action::AttackGround(aim)]);
    s.units[2].pos = [5000., 0.];
    s.bot(0);
    assert_eq!(s.units[0].orders, [Action::AttackGround(aim)]);
    s.units[1].pos = aim;
    s.bot(0);
    assert!(!s.units[0].orders.contains(&Action::AttackGround(aim)));
}

#[test]
fn counter_battery_uses_a_spotted_position_and_ignores_other_contacts() {
    let mut s = tactical_fixture(&[
        "sdf_tremor_cannon",
        "sdf_trooper",
        "sdf_mortar_team",
        "sdf_scout_walker",
    ]);
    s.units[0].pos = [-2200., -2000.];
    s.units[3].pos = [-2200., 0.];
    s.units[3].return_fire = true;
    s.units[0].timers = vec![0.; s.units[0].ammo.len()];
    assert!(!order(&mut s, 2, Action::CounterBattery(true)));
    for u in &mut s.units[1..3] {
        u.owner = 1;
        u.team = 1;
        u.return_fire = true;
        u.timers = vec![0.; u.ammo.len()];
    }
    s.units[1].pos = [-2200., 60.];
    s.units[2].pos = [2200., 0.];
    assert!(s.visible(&s.units[1]));
    assert!(!s.visible(&s.units[2]));
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    advance(&mut s, HZ);
    assert!(s.units[0].orders.is_empty() && s.units[0].target.is_none());
    let spotted = [-2200., 120.];
    s.units[2].pos = spotted;
    assert!(s.visible(&s.units[2]));
    assert!(order(&mut s, 1, Action::ReturnFire(true)));
    advance(&mut s, HZ);
    assert!(s.units[0].orders.is_empty());
    assert!(order(&mut s, 1, Action::ReturnFire(false)));
    advance(&mut s, HZ);
    assert_eq!(s.units[0].orders, [Action::AttackGround(spotted)]);
    assert_eq!(s.for_seat(1).units[0].battery, Battery::default());
    let initial = s.units[0].ammo[0];
    for u in &mut s.units[1..3] {
        u.pos = [2200., 0.];
    }
    // The tracked gun turns 90 degrees before aiming at the saved point.
    let reply = battery_response_ticks(&s.units[0], spotted);
    advance(&mut s, reply);
    assert_eq!(s.units[0].shot.unwrap().1, spotted);
    advance(&mut s, 45 * HZ);
    assert_eq!(s.units[0].ammo[0], initial - 3);
    assert!(s.units[0].orders.is_empty());
    assert!(s.units[0].battery.counter_battery);
}

#[test]
fn smoke_shells_consume_the_same_finite_stock_and_never_damage_the_impact_area() {
    for id in [
        "sdf_mortar_team",
        "sdf_tremor_cannon",
        "sdf_field_gun_bombast",
        "vanguard_plasma_mortar",
        "sdf_bastion_mbt_siege",
    ] {
        let mut s = tactical_fixture(&[id, "sdf_trooper"]);
        let p = [-1200., 0.];
        let gun = &mut s.units[0];
        gun.pos = [-3200., 0.];
        gun.timers = vec![0.; gun.ammo.len()];
        let slot = gun.smoke_mount(p).unwrap();
        gun.ammo[slot] = 1;
        let mut stock = gun.ammo.clone();
        stock[slot] = 0;
        assert!(order(&mut s, 1, Action::SmokeShell(p)));
        for _ in 0..15 * HZ {
            s.step();
            if !s.pending_shells.is_empty() {
                break;
            }
        }
        assert_eq!(s.pending_shells.len(), 1, "{id}");
        assert!(s.smoke.is_empty());
        assert_eq!(s.units[0].ammo, stock);
        assert!(s.units[0].orders.is_empty());
        assert!(!order(&mut s, 1, Action::SmokeShell(p)));
        s.units[1].pos = p;
        let hp = s.units[1].hp;
        let arrival = s.pending_shells[0].landing - s.tick;
        advance(&mut s, arrival);
        assert_eq!(s.smoke.len(), 1);
        assert_eq!(s.smoke[0].end - s.smoke[0].start, 45 * HZ);
        assert!(distance(s.smoke[0].pos, p) < s.smoke[0].radius);
        assert_eq!(s.units[1].hp, hp);
        assert_eq!(s.units[1].morale, 100.);
        assert!(s.pending_shells.is_empty());
    }
}

#[test]
fn a_howitzer_cannot_launch_smoke_from_an_empty_explosive_reserve() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
    let gun = &mut s.units[0];
    gun.pos = [-3200., 0.];
    gun.timers = vec![0.; gun.ammo.len()];
    gun.ammo[0] = 1;
    let p = [-1000., 0.];
    assert!(order(&mut s, 1, Action::AttackGround(p)));
    for _ in 0..10 * HZ {
        s.step();
        if !s.pending_shells.is_empty() {
            break;
        }
    }
    assert_eq!(s.pending_shells.len(), 1);
    assert_eq!(s.units[0].ammo[0], 0);
    assert!(!order(&mut s, 1, Action::SmokeShell(p)));
}

#[test]
fn hold_fire_tracks_without_spending_a_round_and_releases_a_ready_shot() {
    let mut s = aa_match("sdf_bastion_mbt", "vanguard_command_squad", [-4800., 0.]);
    s.units[0].pos = [-4900., 0.];
    s.units[1].ammo.fill(0);
    let ammo = s.units[0].ammo.clone();
    assert!(order(&mut s, 1, Action::ReturnFire(true)));
    advance(&mut s, 4 * HZ);
    assert_eq!(s.units[0].target, Some(2));
    assert!(
        s.units[0]
            .weapons
            .iter()
            .any(|w| w.required > 0 && w.aim >= w.required)
    );
    assert_eq!(s.units[0].ammo, ammo);
    assert!(s.units[0].shot.is_none());
    assert!(order(&mut s, 1, Action::ReturnFire(false)));
    s.step();
    assert!(s.units[0].shot.is_some());
}

#[test]
fn hold_fire_answers_an_incoming_shot_with_the_prepared_weapon() {
    let mut s = aa_match("sdf_bastion_mbt", "sdf_bastion_mbt", [-4800., 0.]);
    s.units[0].pos = [-4900., 0.];
    s.units[1].heading = std::f32::consts::PI;
    assert!(order(&mut s, 1, Action::ReturnFire(true)));
    assert!(order(&mut s, 1, Action::Attack(2)));
    advance(&mut s, 4 * HZ);
    assert!(s.units.iter().all(|u| u.shot.is_none()));
    s.units[1].return_fire = false;
    for _ in 0..10 * HZ {
        s.step();
        if s.units[1].shot.is_some() {
            break;
        }
    }
    assert!(s.units[1].shot.is_some());
    assert_eq!(s.units[0].retaliate, Some(2));
    s.step();
    assert!(s.units[0].shot.is_some());
    assert!(s.units[0].return_fire);
}

#[test]
fn hold_fire_keeps_a_queued_ground_strike_ready_until_released() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
    s.units[0].pos = [-3200., 0.];
    let ammo = s.units[0].ammo.clone();
    s.units[0].timers = vec![0.; ammo.len()];
    let strike = Action::AttackGround([-1000., 0.]);
    let next = Action::Move([-3100., 0.]);
    assert!(order(&mut s, 1, Action::ReturnFire(true)));
    assert!(order(&mut s, 1, strike));
    assert!(s.command(0, &[1], next, true));
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[0].orders, [strike, next]);
    assert_eq!(s.units[0].ammo, ammo);
    assert!(s.pending_shells.is_empty());
    assert!(order(&mut s, 1, Action::ReturnFire(false)));
    s.step();
    assert_eq!(s.pending_shells.len(), 1);
}

#[test]
fn artillery_veterans_aim_pack_and_set_up_faster() {
    let mut times = Vec::new();
    for rank in 0..3 {
        let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
        let gun = &mut s.units[0];
        gun.timers = vec![0.; gun.ammo.len()];
        gun.veterancy = rank;
        gun.pos = [-3200., 0.];
        assert!(order(&mut s, 1, Action::SmokeShell([-1000., 0.])));
        s.step();
        let aim = s.units[0].weapons[0].required;
        advance(&mut s, 9 * HZ);
        assert!(order(&mut s, 1, Action::Fast([-3100., 0.])));
        s.step();
        let Emplacement::Packing(pack) = s.units[0].battery.position else {
            panic!()
        };
        advance(&mut s, pack);
        let Emplacement::SettingUp(setup) = s.units[0].battery.position else {
            panic!()
        };
        times.push([aim, pack, setup]);
    }
    assert!(
        times.windows(2).all(|p| (0..3).all(|i| p[1][i] < p[0][i])),
        "{times:?}"
    );
}

#[test]
fn cpu_batteries_leave_after_the_last_round_and_keep_driving_through_reviews() {
    for (kind, tow) in [
        ("sdf_tremor_cannon", false),
        ("sdf_field_gun_bombast", true),
    ] {
        let mut s = tactical_fixture(&[kind, "sdf_transport_truck"]);
        s.units[0].pos = [-3200., 0.];
        s.units[1].pos = [-3220., 0.];
        if tow {
            s.units[0].last_tow = Some(2);
        } else {
            s.units.pop();
        }
        let start = s.units[0].pos;
        let ammo = s.units[0].ammo[0];
        s.units[0].timers = vec![0.; s.units[0].ammo.len()];
        assert!(order(&mut s, 1, Action::AttackGround([-1000., 0.])));
        let mut hitched = false;
        for _ in 0..48 * HZ {
            s.bot(0);
            s.step();
            let gun = &s.units[0];
            if gun.ammo[0] > ammo - 3 {
                assert_eq!(gun.pos, start);
            }
            hitched |= gun.hitched();
            if gun.present()
                && distance(gun.pos, start) > 100.
                && (!tow || hitched)
                && gun.orders.is_empty()
                && gun.battery.position == Emplacement::Ready
            {
                break;
            }
        }
        assert_eq!(hitched, tow, "{kind}");
        assert_eq!(s.units[0].ammo[0], ammo - 3);
        assert!(
            s.units[0].present() && distance(s.units[0].pos, start) > 100.,
            "{kind} {:?}",
            s.units[0].orders
        );
        let gun = &s.units[0];
        assert_eq!(gun.battery.position, Emplacement::Ready, "{kind}");
        let target = [-1000., 0.];
        assert_eq!(
            gun.battery_turn_delay(target),
            0.,
            "{kind} facing {}",
            gun.heading
        );
        assert!(order(&mut s, 1, Action::AttackGround(target)));
        s.step();
        assert_eq!(s.units[0].battery.position, Emplacement::Ready, "{kind}");
    }
}

#[test]
fn short_range_counter_fire_arrives_before_the_shooter_clears_its_position() {
    // No sight of the launch position. The defending gun is pointing
    // down the lane and has to observe the shells to answer.
    for kind in ["sdf_tremor_cannon", "sdf_light_howitzer"] {
        // At nine kilometres the towing truck has time to hitch,
        // accelerate through its turn and clear the launch site.
        for range in [2200., 9000.] {
            let mut moved = 0;
            let mut arrived = 0;
            for seed in 1..=12 {
                let mut s =
                    tactical_fixture(&[kind, "vanguard_light_howitzer", "sdf_transport_truck"]);
                s.rng = seed * 113;
                let start = [-7217., 8.];
                let defender = [start[0] + range, start[1]];
                s.units[0].pos = start;
                s.units[1].pos = defender;
                s.units[1].team = 1;
                s.units[1].owner = 1;
                s.units[1].heading = PI;
                if s.units[0].data().towed() {
                    s.units[2].pos = [-7206.5, 8.];
                    s.units[0].last_tow = Some(3);
                } else {
                    s.units.pop();
                }
                for u in &mut s.units {
                    u.hp = u.data().hp;
                    u.timers = vec![0.; u.ammo.len()];
                }
                assert!(!s.visible(&s.units[0]));
                assert!(s.command(1, &[2], Action::CounterBattery(true), false));
                assert!(order(
                    &mut s,
                    1,
                    Action::AttackGround([defender[0] - 200., 8.])
                ));
                for _ in 0..35 * HZ {
                    s.bot(0);
                    s.step();
                    if s.pending_shells
                        .iter()
                        .any(|p| distance(p.aim, start) < 120. && p.landing == s.tick + 1)
                    {
                        let u = &s.units[s.index(1).unwrap()];
                        let pos = u
                            .mounted
                            .map_or(u.pos, |id| s.units[s.index(id).unwrap()].pos);
                        // Measure the head start independently of shell scatter.
                        moved += usize::from(distance(start, pos) >= 20.);
                        arrived += 1;
                        break;
                    }
                }
            }
            eprintln!("{kind} {range} m, first impacts {arrived}, moved 20 m {moved}");
            assert_eq!(arrived, 12);
            if range < 3000. {
                assert_eq!(moved, 0);
            } else {
                assert!(moved >= 10);
            }
        }
    }
}

#[test]
fn cpu_screens_an_advancing_squad_against_a_dug_in_defender() {
    let mut s = tactical_fixture(&["sdf_mortar_team", "sdf_trooper", "vanguard_infantry"]);
    s.units[0].pos = [-3200., 0.];
    s.units[1].pos = [-2200., 0.];
    s.units[2].pos = [-2550., 0.];
    s.units[2].team = 1;
    s.units[2].owner = 1;
    s.units[2].dug_in = true;
    for u in &mut s.units {
        u.hp = u.data().hp;
        u.timers = vec![0.; u.ammo.len()];
    }
    assert!(order(&mut s, 2, Action::Fast([-2600., 0.])));
    assert!(s.visible(&s.units[2]));
    s.bot(0);
    let [Action::SmokeShell(p)] = s.units[0].orders[..] else {
        panic!("expected smoke, got {:?}", s.units[0].orders)
    };
    assert!(distance(p, s.units[2].pos) < 60.);
    assert!(distance(p, s.units[1].pos) > 250.);
}

#[test]
fn a_reloading_cpu_gun_waits_for_a_fresh_fix() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon", "vanguard_infantry", "sdf_scout_walker"]);
    s.units[0].pos = [-2200., -2000.];
    s.units[2].pos = [-2200., 0.];
    s.units[0].timers = vec![30., 0.];
    s.units[1].team = 1;
    s.units[1].owner = 1;
    s.units[1].pos = [-2200., 100.];
    assert!(s.visible(&s.units[1]));
    s.bot(0);
    assert!(s.units[0].orders.is_empty());
    s.units[1].pos = [-2200., 200.];
    s.units[0].timers[0] = 0.;
    s.bot(0);
    assert_eq!(s.units[0].orders, [Action::AttackGround(s.units[1].pos)]);
}

#[test]
fn siege_escorts_can_defend_the_guns_from_a_hunter_tank() {
    let siege = &catalog().starters[2];
    assert!(
        siege
            .cards
            .iter()
            .any(|c| catalog().units[c.unit].id == "sdf_hwt_lascannon")
    );
    let mut s = tactical_fixture(&["sdf_hwt_lascannon", "vanguard_hunter_tank"]);
    s.units[0].pos = [-500., 0.];
    s.units[1].pos = [0., 0.];
    s.units[1].heading = PI;
    assert!(s.units[0].data().weapons[0].can_penetrate(&s.units[0], &s.units[1]));
}

#[test]
fn hitching_waits_for_the_crew_after_the_truck_arrives() {
    for rank in 0..3 {
        let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
        let start = [-2200., 0.];
        s.units[0].pos = start;
        let gun = &mut s.units[1];
        gun.pos = start;
        gun.last_tow = Some(1);
        gun.veterancy = rank;
        let delay = gun.hitch_ticks();
        assert_eq!(delay, [150, 135, 120][rank as usize]);
        assert!(order(&mut s, 2, Action::Fast([-1800., 0.])));
        advance(&mut s, delay);
        assert!(!s.units[1].hitched());
        assert_eq!(s.units[0].pos, start);
        s.step();
        assert!(s.units[1].hitched());
    }
}

mod counter_pricing;

mod artillery_facing;

mod queued_unload;

mod artillery_minimum;
mod battery_supply;
mod fob_refill;

mod assault;

#[test]
fn friendly_view_redacts_aim_for_the_entire_exposure_window() {
    let mut s = playing();
    s.units.push(Unit {
        id: 1,
        kind: kind("sdf_bastion_commander"),
        hp: 100.,
        pos: [4., 8.],
        shot: Some((1, [20., 30.])),
        ..Default::default()
    });
    s.tick = Unit::EXPOSURE_TICKS;
    assert_eq!(s.for_seat(0).units[0].shot, Some((1, s.units[0].pos)));
    s.tick += 1;
    assert_eq!(s.for_seat(0).units[0].shot, None);
}

mod shelter;
