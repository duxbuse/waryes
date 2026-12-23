use super::*;
use Action::*;

#[test]
fn queued_unload_waits_for_the_route_and_keeps_the_return_leg() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    let start = [-2200., 0.];
    let drop = [-1800., 0.];
    s.units[0].pos = start;
    s.units[1].mounted = Some(1);
    assert!(order(&mut s, 1, Move(drop)));
    assert!(s.command(0, &[1], Unload, true));
    assert_eq!(s.units[0].orders, [Move(drop), Unload]);
    assert_eq!(s.units[1].mounted, Some(1));
    assert!(s.command(0, &[1], Fast(start), true));
    advance(&mut s, 60 * HZ);
    assert!(s.units[1].present() && distance(s.units[1].pos, drop) < 30.);
    assert!(distance(s.units[0].pos, start) < 3.);
}

#[test]
fn a_queued_fire_mission_after_unloading_belongs_to_the_gun() {
    for route in [
        vec![Move([-1800., 0.]), Unload],
        vec![UnloadAt([-1800., 0.])],
        vec![Fast([-1800., 0.])],
    ] {
        let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
        s.units[0].pos = [-2200., 0.];
        s.units[1].mounted = Some(1);
        s.units[1].timers = vec![0.];
        let ammo = s.units[1].ammo[0];
        let aim = [-700., 0.];
        for action in route {
            assert!(s.command(0, &[1], action, true));
        }
        assert!(s.command(0, &[1], AttackGround(aim), true));
        assert!(s.units[1].hitched());
        let mut cancelled = s.clone();
        assert!(order(&mut cancelled, 1, Stop));
        assert!(order(&mut cancelled, 1, Unload));
        advance(&mut cancelled, 35 * HZ);
        assert_eq!(cancelled.units[1].ammo[0], ammo);
        advance(&mut s, 75 * HZ);
        let gun = &s.units[1];
        assert!(gun.present() && distance(gun.pos, [-1800., 0.]) < 30.);
        assert_eq!(gun.shot.unwrap().1, aim);
        assert_eq!(gun.ammo[0], ammo - 3);
        assert!(gun.orders.is_empty() && s.units[0].orders.is_empty());
    }
}

#[test]
fn volley_tow_face_and_fire_again_survives_the_hitch() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    s.units[1].timers = vec![0.];
    assert!(order(&mut s, 1, Unload));
    let ammo = s.units[1].ammo[0];
    assert!(order(&mut s, 2, AttackGround([-1100., 0.])));
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 2,
            movement: Travel::Fast,
            dest: [-1800., 0.],
            heading: 0.,
            queue: true
        }
    ));
    assert!(s.command(0, &[2], AttackGround([-650., 0.]), true));
    advance(&mut s, 90 * HZ);
    let gun = &s.units[1];
    assert_eq!(gun.shot.unwrap().1, [-650., 0.]);
    assert_eq!(gun.ammo[0], ammo - 6);
    assert!(gun.orders.is_empty() && distance(gun.pos, [-1800., 0.]) < 30.);
}

#[test]
fn a_fast_waypoint_before_unloading_does_not_take_the_squads_fire_order() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    let aim = [-1670., 0.];
    for a in [
        Fast([-2000., 0.]),
        Move([-1800., 0.]),
        Unload,
        AttackGround(aim),
        Fast([-2200., 0.]),
    ] {
        assert!(s.command(0, &[1], a, true));
    }
    for _ in 0..50 * HZ {
        s.step();
        if s.units[1].present() {
            assert!(distance(s.units[1].pos, [-1800., 0.]) < 30.);
            assert_eq!(s.units[1].orders, [AttackGround(aim)]);
            assert_eq!(s.units[0].orders, [Fast([-2200., 0.])]);
            return;
        }
    }
    panic!("squad never unloaded");
}

#[test]
fn queue_pickup_then_unload_and_fire_from_the_squad() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_trooper"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2100., 0.];
    s.units[1].timers = vec![0.; 2];
    assert!(order(&mut s, 2, Mount(1)));
    assert!(!s.command(0, &[2], AttackGround([-1800., 0.]), true));
    assert!(s.command(0, &[2], Unload, true));
    assert!(s.command(0, &[2], AttackGround([-1800., 0.]), true));
    assert_eq!(
        s.units[0].orders,
        [Pickup(2), Unload, FireAfterUnload([-1800., 0.])]
    );
    advance(&mut s, 12 * HZ);
    assert!(s.units[1].present() && s.units[1].shot.is_some());
}

#[test]
fn queued_unload_wont_replace_a_full_plan_or_order_another_players_gun() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    s.units[1].owner = 1;
    for _ in 0..31 {
        assert!(s.command(0, &[1], Move([-2100., 0.]), true));
    }
    assert!(s.command(0, &[1], Unload, true));
    assert!(!s.command(0, &[1], Unload, true));
    assert_eq!(s.units[0].orders.len(), 32);
    assert!(s.units[1].hitched());
    assert!(order(&mut s, 1, Stop));
    assert!(s.command(0, &[1], Unload, true));
    assert!(!s.command(0, &[1], AttackGround([-1800., 0.]), true));
}

#[test]
fn queued_single_drag_moves_the_reserved_transport_then_unloads_and_fires() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2150., 0.];
    s.units[1].timers = vec![0.];
    let dest = [-1800., 0.];
    let aim = [-700., 0.];
    assert!(order(&mut s, 2, Mount(1)));
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 2,
            movement: Travel::Normal,
            dest,
            heading: 0.,
            queue: true
        }
    ));
    assert_eq!(s.units[1].orders, [Mount(1)]);
    assert_eq!(
        s.units[0].orders,
        [Pickup(2), Move(dest), Face(Facing::Heading(0.))]
    );
    assert!(s.command(0, &[2], Unload, true));
    assert!(s.command(0, &[2], AttackGround(aim), true));
    advance(&mut s, 85 * HZ);
    assert!(distance(s.units[1].pos, dest) < 30.);
    assert_eq!(s.units[1].shot.unwrap().1, aim);
}
