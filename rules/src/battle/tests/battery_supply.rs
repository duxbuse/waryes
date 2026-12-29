use super::*;
use Action::*;

#[test]
fn mobile_supply_stops_at_30_metres_for_all_trucks_and_helicopters() {
    for source in catalog().units.iter().filter(|u| u.mobile_supply()) {
        let mut s = tactical_fixture(&[&source.id, "sdf_trooper", "sdf_trooper"]);
        for (u, offset) in s.units.iter_mut().zip([0., 30., -30.1]) {
            u.pos = [-2200. + offset, 0.];
            u.ammo.fill(0);
            u.smoke_spent = true;
            u.return_fire = true;
        }
        advance(&mut s, 4 * HZ);
        assert!(s.units[1].ammo[0] > 0, "{} missed the boundary", source.id);
        assert_eq!(s.units[1].smoke_spent, source.helicopter);
        assert_eq!(s.units[2].ammo[0], 0, "{} exceeded 30 m", source.id);
        assert!(s.units[2].smoke_spent);
    }
}

#[test]
fn cpu_truck_rearms_two_dispersed_guns_without_calling_them_back_to_the_gate() {
    // A full 155 mm magazine costs 1,200 points. Only a heavy load has
    // enough left over to service another gun without visiting a base.
    let mut s = tactical_fixture(&[
        "support_truck_heavy",
        "sdf_tremor_cannon",
        "sdf_tremor_cannon",
    ]);
    for (u, x) in s.units.iter_mut().zip([-2160., -2200., -1950.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.ammo.fill(0);
        u.timers = vec![0.; u.ammo.len()];
    }
    for _ in 0..60 * HZ {
        s.bot(0);
        s.step();
        assert!(s.units[0].orders.first() != Some(&Sell));
        if s.units[1..].iter().all(|u| u.ammo[0] > 0) {
            break;
        }
    }
    for (u, x) in s.units[1..].iter().zip([-2200., -1950.]) {
        assert!(u.ammo[0] > 0, "{} empty at {:?}", u.id, u.pos);
        assert_eq!(u.pos, [x, 0.]);
    }
}

#[test]
fn cpu_disperses_idle_guns_outside_one_blind_barrage() {
    let mut s = tactical_fixture(&["sdf_light_howitzer"; 3]);
    for (i, u) in s.units.iter_mut().enumerate() {
        u.pos = [-2200. + i as f32 * 14., 0.];
        u.hp = u.data().hp;
        u.timers = vec![0.; u.ammo.len()];
    }
    s.bot(0);
    let plans = s
        .units
        .iter()
        .map(|u| u.firing_position(true))
        .collect::<Vec<_>>();
    for (i, &a) in plans.iter().enumerate() {
        for &b in &plans[..i] {
            assert!(distance(a, b) >= 216., "{plans:?}");
        }
    }
    assert!(
        plans.iter().all(|&p| distance(p, plans[0]) <= 310.),
        "{plans:?}"
    );
}

#[test]
fn cpu_orders_one_supply_truck_from_its_deck_when_a_gun_runs_low() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"]);
    s.units[0].pos = [-2200., 0.];
    s.units[0].ammo[0] = 0;
    let truck = s.decks[0]
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "support_truck")
        .unwrap();
    s.remaining[0].fill(0);
    s.remaining[0][truck] = s.decks[0].cards[truck].quantity;
    s.credits[0] = 110;
    s.bot(0);
    s.bot(0);
    let trucks = s
        .inbound()
        .filter(|d| catalog().units[s.decks[0].cards[d.card].unit].id == "support_truck")
        .count();
    assert_eq!(trucks, 1);
    assert_eq!(s.credits[0], 55);
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn scooting_guns_reserve_separate_destinations_in_the_same_review() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon"; 3]);
    for (i, u) in s.units.iter_mut().enumerate() {
        u.pos = [-7217. + i as f32 * 250., 8.];
        u.battery.position = Emplacement::Fired;
        u.shot = Some((0, [3000., 0.]));
    }
    s.relocate_batteries(0);
    for (i, u) in s.units.iter().enumerate() {
        let p = u.firing_position(true);
        assert!(distance(p, u.pos) >= 120., "{:?} to {:?}", u.pos, p);
        for other in &s.units[..i] {
            let gap = distance(p, other.firing_position(true));
            assert!(gap >= 240., "{gap} m");
        }
    }
}

#[test]
fn a_blind_barrage_at_max_range_cannot_reach_the_next_reserved_gun() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon", "sdf_tremor_cannon"]);
    s.units[1].pos = [8000., 0.];
    s.units[1].owner = 1;
    s.units[1].team = 1;
    let aim = s.units[1].pos;
    let mut widest = 0_f32;
    for (kind, data) in catalog().units.iter().enumerate() {
        if data.deployment.is_none() {
            continue;
        }
        let w = &data.weapons[0];
        let Some(profile) = w.artillery else {
            continue;
        };
        s.units[0].kind = kind;
        s.units[0].pos = [aim[0] - w.range, aim[1]];
        assert!(!s.observes_ground(0, aim));
        let radius = s.shell_spread(&s.units[0], 0, aim, true) + f32::from(profile.blast_radius);
        widest = widest.max(radius);
    }
    eprintln!("Largest blind counter-battery radius {widest:.2} m");
    assert!(widest <= 216.);
}

#[test]
fn resupply_stays_in_range_until_repairs_finish_before_queued_departure() {
    for mover in [1, 2] {
        let mut s = tactical_fixture(&["support_truck", "sdf_bastion_mbt"]);
        for (u, x) in s.units.iter_mut().zip([-2200., -2190.]) {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
        }
        s.units[1].hp *= 0.75;
        s.units[1].smoke_spent = true;
        let i = (mover - 1) as usize;
        let start = s.units[i].pos;
        let goal = [start[0] + if mover == 1 { -70. } else { 70. }, 0.];
        assert!(order(&mut s, mover, Resupply(3 - mover)));
        assert!(s.command(0, &[mover], Move(goal), true));
        advance(&mut s, 4 * HZ);
        assert_eq!(s.units[i].pos, start);
        assert!(!s.units[1].smoke_spent);
        advance(&mut s, 15 * HZ);
        assert_eq!(s.units[1].hp, s.units[1].data().hp);
        assert_eq!(s.units[0].supply_points, 710);
        assert_eq!(s.units[i].pos, goal);
    }
}

#[test]
fn resupply_follows_a_relocated_friendly_truck_and_rejects_invalid_targets() {
    let mut s = tactical_fixture(&["support_truck", "sdf_bastion_mbt", "sdf_trooper"]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2100., -2300.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
    }
    s.units[1].ammo[0] -= 1;
    assert!(!order(&mut s, 1, Resupply(1)));
    assert!(!order(&mut s, 2, Resupply(3)));
    s.units[0].team = 1;
    assert!(!order(&mut s, 2, Resupply(1)));
    s.units[0].team = 0;
    s.units[0].supply_points = 0;
    assert!(!order(&mut s, 2, Resupply(1)));
    s.units[0].supply_points = 750;
    assert!(order(&mut s, 2, Resupply(1)));
    advance(&mut s, HZ);
    s.units[0].pos = [-2320., 0.];
    advance(&mut s, 30 * HZ);
    assert!((29.0..=30.).contains(&distance(s.units[0].pos, s.units[1].pos)));
    assert_eq!(s.units[1].ammo[0], s.units[1].data().weapons[0].ammo);
    assert!(s.units[1].orders.is_empty());
}

#[test]
fn resupply_group_finds_space_around_the_same_truck() {
    let mut s = tactical_fixture(&[
        "support_truck",
        "sdf_bastion_mbt",
        "sdf_bastion_mbt",
        "sdf_bastion_mbt",
    ]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2120., -2100., -2080.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        for rounds in &mut u.ammo {
            *rounds -= 1;
        }
    }
    assert_eq!(s.command_count(0, &[1, 2, 3, 4], Resupply(1), false), 3);
    advance(&mut s, 35 * HZ);
    for u in &s.units[1..] {
        assert_eq!(
            u.ammo[0],
            u.data().weapons[0].ammo,
            "{} at {:?}",
            u.id,
            u.pos
        );
        assert!(distance(s.units[0].pos, u.pos) <= 30.);
    }
}

#[test]
fn resupply_can_queue_an_empty_truck_via_a_fob_to_a_gun() {
    let mut s = tactical_fixture(&["support_fob", "support_truck", "sdf_tremor_cannon"]);
    for (u, x) in s.units.iter_mut().zip([-2500., -2220., -2100.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
    }
    s.units[1].supply_points = 0;
    s.units[2].ammo[0] = 0;
    assert!(order(&mut s, 2, Resupply(1)));
    assert!(s.command(0, &[2], Resupply(3), true));
    advance(&mut s, 60 * HZ);
    assert_eq!(s.units[0].supply_points, 15250);
    assert_eq!(s.units[1].supply_points, 0);
    assert_eq!(s.units[2].ammo[0], 15);
    assert!(s.units[1].orders.is_empty());
}

#[test]
fn queued_resupply_allows_an_empty_gun_to_plan_fire_from_the_service_stop() {
    for smoke in [false, true] {
        let mut s = tactical_fixture(&["support_truck", "sdf_tremor_cannon"]);
        for (u, x) in s.units.iter_mut().zip([-2400., -2100.]) {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
            u.timers = vec![0.; u.ammo.len()];
        }
        s.units[1].ammo[0] = 0;
        let aim = [-200., 0.];
        let fire = if smoke {
            SmokeShell(aim)
        } else {
            AttackGround(aim)
        };
        assert!(!s.command(0, &[2], fire, true));
        assert!(s.command(0, &[2], Resupply(1), true));
        assert!(!s.command(0, &[2], fire, false));
        assert!(s.command(0, &[2], fire, true));
        assert_eq!(s.units[1].ammo[0], 0);
        for _ in 0..90 * HZ {
            s.step();
            if s.units[1].orders.is_empty() {
                break;
            }
        }
        assert!(s.units[1].orders.is_empty());
        assert_eq!(s.units[1].ammo[0], if smoke { 14 } else { 12 });
    }
}

#[test]
fn queued_resupply_follows_a_towed_fast_move() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer", "support_truck"]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2200., -1900.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
        u.timers = vec![0.; u.ammo.len()];
    }
    s.units[1].mounted = Some(1);
    assert!(order(&mut s, 1, Unload));
    s.units[1].ammo[0] = 0;
    assert!(s.command(0, &[2], Fast([-1970., 0.]), true));
    assert!(s.command(0, &[2], Resupply(3), true));
    assert!(s.command(0, &[2], Move([-1820., 0.]), true));
    advance(&mut s, 100 * HZ);
    assert!(s.units[1].present() && s.units[1].orders.is_empty());
    assert_eq!(s.units[1].ammo[0], s.units[1].data().weapons[0].ammo);
    assert_eq!(s.units[1].pos, [-1820., 0.]);
}

#[test]
fn queued_resupply_cannot_grant_free_shots_when_the_truck_runs_dry() {
    let mut s = tactical_fixture(&["support_truck", "sdf_tremor_cannon"]);
    s.units[0].pos = [-2400., 0.];
    s.units[1].pos = [-2100., 0.];
    s.units[1].ammo[0] = 0;
    let goal = [-2020., 0.];
    for action in [Resupply(1), AttackGround([400., 0.]), Move(goal)] {
        assert!(s.command(0, &[2], action, true));
    }
    s.units[0].supply_points = 0;
    advance(&mut s, 30 * HZ);
    assert_eq!(s.units[1].pos, goal);
    assert!(s.units[1].shot.is_none());
    assert_eq!(s.units[1].ammo[0], 0);
}

#[test]
fn crowded_resupply_leaves_room_for_the_last_tank() {
    // A column, a front rank already on the ring, and a queued approach.
    for (width, start, queued) in [(1, 62., false), (3, 28., false), (6, 80., true)] {
        let mut names = vec!["support_truck_heavy"];
        names.extend(["sdf_bastion_mbt"; 18]);
        let mut s = tactical_fixture(&names);
        let center = [-8000., 0.];
        s.units[0].pos = center;
        s.units[0].hp = s.units[0].data().hp;
        for (n, u) in s.units[1..].iter_mut().enumerate() {
            let row = (n / width) as f32;
            let file = (n % width) as f32 - (width - 1) as f32 * 0.5;
            u.pos = [center[0] + start + 12. * row, 12. * file];
            u.hp = u.data().hp;
            u.ammo[0] -= 1;
        }
        // Submit the rear first to catch selection-order-dependent parking.
        let ids: Vec<_> = s.units[1..].iter().rev().map(|u| u.id).collect();
        if queued {
            for i in 1..s.units.len() {
                let [x, z] = s.units[i].pos;
                assert!(s.command(0, &[s.units[i].id], Move([x - 22., z]), false));
            }
        }
        assert_eq!(s.command_count(0, &ids, Resupply(1), queued), ids.len());
        advance(&mut s, 90 * HZ);
        assert_eq!(s.units[0].pos, center);
        assert!(s.units[1..].iter().any(|u| distance(u.pos, center) < 20.));
        for (i, u) in s.units.iter().enumerate().skip(1) {
            assert!(
                distance(u.pos, center) <= 30.,
                "tank {} at {:?}, width {width}",
                u.id,
                u.pos
            );
            assert_eq!(u.ammo[0], u.data().weapons[0].ammo);
            assert!(u.orders.is_empty());
            for other in &s.units[1..i] {
                assert!(distance(u.pos, other.pos) >= 9.99);
            }
        }
    }
}

#[test]
fn refill_trip_returns_each_supply_vehicle_to_its_post() {
    for vehicle in catalog().units.iter().filter(|u| u.mobile_supply()) {
        let mut s = tactical_fixture(&[
            &vehicle.id,
            "support_fob",
            "support_fob",
            "support_fob",
            "support_fob",
        ]);
        let post = [-2200., 0.];
        for (u, x) in s
            .units
            .iter_mut()
            .zip([-2200., -2340., -2030., -2470., -1740.])
        {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
        }
        s.units[1].supply_points = 0;
        s.units[2].team = 1;
        s.units[0].supply_points = 45;
        assert!(order(&mut s, 1, Refill));
        advance(&mut s, 60 * HZ);
        let u = &s.units[0];
        assert_eq!(u.supply_points, vehicle.supply_capacity);
        assert_eq!(
            s.units[3].supply_points,
            16000 - (vehicle.supply_capacity - 45)
        );
        assert_eq!(s.units[4].supply_points, 16000);
        assert_eq!(u.pos, post);
        assert!(u.orders.is_empty());
    }
}

#[test]
fn refill_trip_reroutes_when_stock_changes_and_returns_with_a_partial_load() {
    let mut s = tactical_fixture(&["support_truck", "support_fob", "support_fob"]);
    let post = [-2200., 0.];
    for (u, x) in s.units.iter_mut().zip([-2200., -2450., -2555.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
    }
    assert!(!order(&mut s, 1, Refill));
    s.units[0].supply_points = 0;
    s.units[2].supply_points = 140;
    assert!(!order(&mut s, 2, Refill));
    assert!(!order(&mut s, 1, Refilling { fob: 2, home: post }));
    assert!(order(&mut s, 1, Refill));
    advance(&mut s, HZ);
    assert!(distance(s.units[0].pos, post) > 1.);
    assert!(s.units[0].heading.abs() > 0.);
    s.units[1].supply_points = 0;
    advance(&mut s, 60 * HZ);
    assert_eq!(s.units[0].pos, post);
    assert_eq!(s.units[0].supply_points, 140);
    assert_eq!(s.units[2].supply_points, 0);
    assert!(s.units[0].orders.is_empty());
    assert!(!order(&mut s, 1, Refill));
}

#[test]
fn queued_refill_trip_uses_the_delivery_post_and_finishes_before_departure() {
    let mut s = tactical_fixture(&[
        "support_truck",
        "sdf_bastion_mbt",
        "support_fob",
        "support_fob",
    ]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2500., -2000., -2750.]) {
        u.pos = [x, 0.];
        u.hp = u.data().hp;
    }
    s.units[1].ammo[0] -= 1;
    assert!(order(&mut s, 1, Resupply(2)));
    assert!(s.command(0, &[1], Refill, true));
    let goal = [-2300., 0.];
    assert!(s.command(0, &[1], Move(goal), true));
    let mut departure = None;
    for _ in 0..90 * HZ {
        s.step();
        let u = &s.units[0];
        if matches!(u.orders.first(), Some(Refilling { fob: 4, .. })) {
            departure.get_or_insert(u.pos);
        }
        if u.orders.first() == Some(&Move(goal)) {
            assert_eq!(Some(u.pos), departure);
            break;
        }
    }
    assert!(departure.is_some_and(|p| distance(p, s.units[1].pos) <= 30.));
    assert_eq!(s.units[0].orders, [Move(goal)]);
    assert_eq!(s.units[0].supply_points, 750);
    assert_eq!(s.units[2].supply_points, 16000);
    assert!(s.units[3].supply_points < 16000);
    advance(&mut s, 30 * HZ);
    assert_eq!(s.units[0].pos, goal);
}

#[test]
fn group_refill_trip_keeps_individual_posts_and_replaces_a_depleted_fob() {
    let mut s = tactical_fixture(&[
        "support_truck",
        "support_truck",
        "support_heli",
        "support_fob",
        "support_fob",
    ]);
    let posts = [[-8000., -16.], [-8000., 0.], [-8000., 16.]];
    for (u, p) in s
        .units
        .iter_mut()
        .zip(posts.into_iter().chain([[-8270., 0.], [-8550., 0.]]))
    {
        u.pos = p;
        u.hp = u.data().hp;
        u.supply_points = 0;
    }
    s.units[3].supply_points = 900;
    s.units[4].supply_points = 16000;
    assert_eq!(s.command_count(0, &[3, 2, 1, 4], Refill, false), 3);
    advance(&mut s, 75 * HZ);
    for (u, post) in s.units.iter().zip(posts) {
        assert_eq!(u.pos, post);
        assert_eq!(u.supply_points, u.data().supply_capacity);
        assert!(u.orders.is_empty());
    }
    assert_eq!(s.units[3].supply_points, 0);
    assert_eq!(s.units[4].supply_points, 16000 - (3 * 750 - 900));
}

#[test]
fn auto_refill_starts_on_empty_and_completes_a_partial_load_at_the_next_fob() {
    for kind in ["support_truck", "support_heli"] {
        let mut s = tactical_fixture(&[kind, "sdf_bastion_mbt", "support_fob", "support_fob"]);
        let post = [-2200., 0.];
        for (u, x) in s.units.iter_mut().zip([-2200., -2180., -2470., -2750.]) {
            u.pos = [x, 0.];
            u.hp = u.data().hp;
        }
        let cost = s.units[1].data().weapons[0].supply_cost;
        s.units[0].supply_points = cost;
        s.units[2].supply_points = 125;
        assert_eq!(s.command_count(0, &[1, 2, 3], AutoRefill(true), false), 1);
        advance(&mut s, 5 * HZ);
        assert_eq!(s.units[0].pos, post);
        assert!(s.units[0].orders.is_empty());
        s.units[1].ammo[0] -= 1;
        let mut rerouted = false;
        for _ in 0..90 * HZ {
            s.step();
            let u = &s.units[0];
            if u.orders.first() == Some(&Refilling { fob: 4, home: post }) {
                assert_eq!(u.supply_points, 125);
                rerouted = true;
            }
        }
        assert!(rerouted);
        assert_eq!(s.units[0].supply_points, 750);
        assert_eq!(s.units[0].pos, post);
        assert!(s.units[0].orders.is_empty());
        assert_eq!(s.units[2].supply_points, 0);
        assert_eq!(s.units[3].supply_points, 16000 - 625);
        s.units[0].supply_points = 0;
        s.step();
        assert_eq!(s.units[0].orders, [Refilling { fob: 4, home: post }]);
    }
}

#[test]
fn auto_refill_waits_for_orders_and_stock_and_can_be_switched_off() {
    let mut s = tactical_fixture(&["support_truck", "support_fob"]);
    for (u, x) in s.units.iter_mut().zip([-2200., -2600.]) {
        u.hp = u.data().hp;
        u.pos = [x, 0.];
        u.supply_points = 0;
    }
    let post = [-2280., 0.];
    s.units[0].heading = PI;
    assert!(order(&mut s, 1, Move(post)));
    assert!(order(&mut s, 1, AutoRefill(true)));
    assert_eq!(s.units[0].orders, [Move(post)]);
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[0].pos, post);
    assert!(s.units[0].orders.is_empty());
    s.units[1].supply_points = 16000;
    s.step();
    assert_eq!(s.units[0].orders, [Refilling { fob: 2, home: post }]);
    assert!(order(&mut s, 1, AutoRefill(false)));
    advance(&mut s, 45 * HZ);
    assert_eq!(s.units[0].supply_points, 750);
    assert_eq!(s.units[0].pos, post);
    s.units[0].supply_points = 0;
    advance(&mut s, 5 * HZ);
    assert!(s.units[0].orders.is_empty());
    assert_eq!(s.units[0].pos, post);
}

#[test]
fn auto_refill_and_direct_fob_orders_reroute_if_another_vehicle_empties_the_base() {
    for automatic in [true, false] {
        let mut s = tactical_fixture(&[
            "support_truck",
            "support_heli",
            "support_fob",
            "support_fob",
        ]);
        // Start the helicopter just outside the service ring. It must fly
        // in and start its transfer before the truck empties the base.
        for (u, x) in s.units.iter_mut().zip([-2470., -2360., -2500., -2800.]) {
            u.hp = u.data().hp;
            u.pos = [x, 0.];
            u.supply_points = 0;
        }
        let post = s.units[1].pos;
        s.units[2].supply_points = 750;
        s.units[3].supply_points = 16000;
        assert!(order(
            &mut s,
            2,
            if automatic {
                AutoRefill(true)
            } else {
                Resupply(3)
            }
        ));
        // The truck gets a head start on the four-second transfer.
        advance(&mut s, 4 * HZ - 1);
        assert!(s.units[1].refill_ticks > 0);
        s.step();
        assert_eq!(s.units[0].supply_points, 750);
        assert_eq!(s.units[2].supply_points, 0);
        assert_eq!(s.units[1].supply_points, 0);
        assert!(
            s.units[1]
                .orders
                .first()
                .is_some_and(|o| matches!(o, Refilling { fob: 4, .. } | Resupply(4)))
        );
        advance(&mut s, 60 * HZ);
        assert_eq!(s.units[1].supply_points, 750);
        assert_eq!(s.units[3].supply_points, 15250);
        assert!(s.units[1].orders.is_empty());
        if automatic {
            assert_eq!(s.units[1].pos, post)
        } else {
            assert!(distance(s.units[1].pos, s.units[3].pos) <= 100.)
        }
    }
}
