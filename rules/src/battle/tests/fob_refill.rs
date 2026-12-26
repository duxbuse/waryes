use super::*;

#[test]
fn cpu_deploys_one_paid_fob_when_available_on_every_map() {
    for map in 0..maps::COUNT {
        for deck in &catalog().starters {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            for seat in 0..2 {
                assert!(s.apply(seat, Order::Deck(deck.clone())));
                s.bot(seat);
                let card = deck
                    .cards
                    .iter()
                    .position(|c| catalog().units[c.unit].id == "support_fob");
                let fobs: Vec<_> = s
                    .units
                    .iter()
                    .filter(|u| u.owner == seat && u.data().id == "support_fob")
                    .collect();
                assert_eq!(
                    fobs.len(),
                    usize::from(card.is_some()),
                    "{} map {map}",
                    deck.id
                );
                if let Some(i) = card {
                    assert_eq!(fobs[0].supply_points, 16000);
                    assert_eq!(s.remaining[seat][i], deck.cards[i].quantity - 1);
                    assert!(s.deployable(seat, i, fobs[0].pos));
                }
            }
        }
    }
}

#[test]
fn fob_supplies_out_to_exactly_100_metres() {
    let mut s = tactical_fixture(&["support_fob", "sdf_tremor_cannon", "sdf_tremor_cannon"]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2100., -2300.1]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.ammo.fill(0);
        u.return_fire = true;
    }
    advance(&mut s, 4 * HZ);
    assert!(s.units[1].ammo[0] > 0);
    assert_eq!(s.units[2].ammo[0], 0);
}

#[test]
fn last_round_is_paid_once_and_leftover_points_cannot_buy_another() {
    let mut s = tactical_fixture(&[
        "support_truck_small",
        "sdf_light_howitzer",
        "sdf_light_howitzer",
    ]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2185., -2215.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.ammo.fill(0);
        u.return_fire = true;
    }
    let price = s.units[1].data().weapons[0].supply_cost;
    s.units[0].supply_points = price + 1;
    advance(&mut s, 6 * HZ);
    assert_eq!(s.units[0].supply_points, 1);
    assert_eq!(s.units[1].ammo[0] + s.units[2].ammo[0], 1);
}

#[test]
fn refill_needs_four_continuous_seconds_and_cannot_overdraw_a_base() {
    for kind in ["support_truck_heavy", "support_heli_small"] {
        let mut s = tactical_fixture(&["support_fob", kind, kind]);
        for (u, x) in s.units.iter_mut().zip([-2200., -2100., -2300.]) {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
            u.supply_points = 0;
        }
        s.units[0].supply_points = 317;
        advance(&mut s, 4 * HZ - 1);
        assert_eq!(s.units[0].supply_points, 317);
        assert!(s.for_seat(0).units[1].refill_ticks > 0);
        s.units[1].pos[0] += 0.1;
        s.units[2].pos[0] -= 0.1;
        s.step();
        s.units[1].pos[0] = -2100.;
        s.units[2].pos[0] = -2300.;
        advance(&mut s, 4 * HZ - 1);
        assert_eq!(s.units[0].supply_points, 317);
        s.step();
        assert_eq!(s.units[0].supply_points, 0);
        assert_eq!(s.units[1].supply_points + s.units[2].supply_points, 317);
        assert!(s.units[0].active_supply_radius().is_none());
    }
}

#[test]
fn cpu_returns_to_a_stocked_fob_and_resumes_deliveries() {
    for kind in ["support_truck", "support_heli"] {
        let mut s = tactical_fixture(&["support_fob", kind, "sdf_tremor_cannon"]);
        for (u, x) in s.units.iter_mut().zip([-2500., -2180., -2200.]) {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
            u.timers = vec![0.; u.ammo.len()];
        }
        s.units[1].supply_points = 0;
        s.units[2].ammo[0] = 0;
        let mut loaded = false;
        for tick in 1..=90 * HZ {
            s.bot(0);
            s.step();
            if !loaded && s.units[1].supply_points > 0 {
                assert!(distance(s.units[0].pos, s.units[1].pos) <= 100.);
                assert_eq!(s.units[0].supply_points, 15250);
                assert_eq!(s.units[1].supply_points, 750);
                println!("{kind} refilled at {:.1}s", tick as f32 / HZ as f32);
                loaded = true;
            }
            if s.units[2].ammo[0] > 0 {
                assert!(distance(s.units[1].pos, s.units[2].pos) <= 30.);
                println!(
                    "{kind} delivered {} rounds at {:.1}s",
                    s.units[2].ammo[0],
                    tick as f32 / HZ as f32
                );
                break;
            }
        }
        assert!(
            loaded && s.units[2].ammo[0] > 0,
            "{kind} at {:?}",
            s.units[1].pos
        );
        let spent = s.units[2].ammo[0] * s.units[2].data().weapons[0].supply_cost;
        assert_eq!(s.units[1].supply_points + spent, 750);
        assert_eq!(s.units[2].pos, [-2200., 0.]);
    }
}

#[test]
fn ai_drains_a_medium_truck_refills_then_serves_the_next_battery() {
    let mut s = tactical_fixture(&[
        "support_fob",
        "support_truck",
        "sdf_tremor_cannon",
        "sdf_tremor_cannon",
    ]);
    for (u, x) in s.units.iter_mut().zip([-2500., -2180., -2200., -1950.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.timers = vec![0.; u.ammo.len()];
        u.ammo.fill(0);
    }
    for _ in 0..90 * HZ {
        s.bot(0);
        s.step();
        if s.units[3].ammo[0] > 0 {
            break;
        }
    }
    assert_eq!(s.units[0].supply_points, 15250);
    assert_eq!(s.units[1].supply_points, 0);
    for (gun, x) in s.units[2..].iter().zip([-2200., -1950.]) {
        assert_eq!(gun.ammo[0], 15);
        assert_eq!(gun.pos, [x, 0.]);
    }
}

#[test]
fn moving_carriers_enemy_bases_and_gates_cannot_refill_cargo() {
    let mut s = tactical_fixture(&["support_truck", "support_fob", "support_heli"]);
    for u in &mut s.units {
        u.hp = u.data().hp;
    }
    s.units[0].supply_points = 0;
    s.units[1].owner = 1;
    s.units[1].team = 1;
    advance(&mut s, 5 * HZ);
    assert_eq!(s.units[0].supply_points, 0);
    s.units[1].owner = 0;
    s.units[1].team = 0;
    s.units[0].orders.push(Action::Move([-2100., 0.]));
    for _ in 0..5 * HZ {
        s.service_units();
    }
    assert_eq!(s.units[0].supply_points, 0);
    s.units[0].orders.clear();
    s.units[0].supply_points = 200;
    advance(&mut s, 4 * HZ);
    assert_eq!(s.units[0].supply_points, 750);
    assert_eq!(s.units[1].supply_points, 15450);
}

#[test]
fn gun_ammo_smoke_and_repairs_only_charge_for_work_done() {
    let mut s = tactical_fixture(&["support_truck", "sdf_trooper", "sdf_tremor_cannon"]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2180., -2220.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.return_fire = true;
    }
    s.units[1].smoke_spent = true;
    s.units[1].ammo[0] -= 1;
    s.units[1].hp *= 0.95;
    s.units[2].ammo[0] -= 3;
    advance(&mut s, 4 * HZ - 1);
    assert_eq!(s.units[0].supply_points, 750);
    advance(&mut s, 6 * HZ);
    let rifle = s.units[1].data().weapons[0].supply_cost;
    assert!(rifle < 25);
    assert_eq!(s.units[0].supply_points, 750 - 10 - 10 - rifle - 3 * 50);
    assert!(!s.units[1].smoke_spent);
    assert_eq!(s.units[1].hp, s.units[1].data().hp);
}
