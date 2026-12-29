use super::*;

fn target(degrees: f32) -> Point {
    let (y, x) = degrees.to_radians().sin_cos();
    [x * 3000., y * 3000.]
}

fn deployed(kind: &str) -> State {
    let mut s = tactical_fixture(&[kind]);
    let gun = &mut s.units[0];
    gun.pos = [0., 0.];
    gun.timers = vec![0.; gun.ammo.len()];
    gun.battery.position = Emplacement::Fired;
    s
}

fn check_turn(s: &mut State, heading: f32) {
    let gun = &s.units[0];
    let start = gun.heading;
    let step = gun.data().turn_rate(gun.veterancy) * STEP;
    let ticks = ((heading - start) / step).ceil() as u32;
    for tick in 1..=ticks {
        s.step();
        let expected = (start + tick as f32 * step).min(heading);
        assert!((s.units[0].heading - expected).abs() < 1e-5, "tick {tick}");
        assert_eq!(s.units[0].aim, 0);
    }
}

#[test]
fn changing_sector_packs_turns_and_sets_up_before_aiming() {
    for kind in ["sdf_light_howitzer", "sdf_tremor_cannon"] {
        let mut s = deployed(kind);
        let pack = s.units[0].pack_ticks();
        let setup = s.units[0].setup_ticks();
        assert!(order(&mut s, 1, Action::AttackGround(target(90.))));
        s.step();
        assert_eq!(s.units[0].battery.position, Emplacement::Packing(pack));
        advance(&mut s, pack - 1);
        assert_eq!(s.units[0].heading, 0.);
        check_turn(&mut s, PI / 2.);
        assert_eq!(s.units[0].battery.position, Emplacement::SettingUp(setup));
        advance(&mut s, setup - 1);
        assert_eq!(s.units[0].aim, 0);
        assert!(s.units[0].shot.is_none());
        s.step();
        assert_eq!(s.units[0].weapons[0].aim, 1);
        let aim = s.units[0].weapons[0].required;
        advance(&mut s, aim - 2);
        assert!(s.units[0].shot.is_none());
        s.step();
        assert_eq!(s.units[0].shot, Some((s.tick, target(90.))));
        assert_eq!(s.units[0].pos, [0., 0.]);
    }
}

#[test]
fn small_corrections_turn_the_tube_without_shifting_the_emplacement() {
    let mut s = deployed("vanguard_light_howitzer");
    for angle in [3., -3.] {
        assert!(order(&mut s, 1, Action::AttackGround(target(angle))));
        s.step();
        assert_eq!(s.units[0].weapon_phase(0), WeaponPhase::Turning);
        assert_eq!(s.units[0].weapons[0].aim, 0);
        advance(&mut s, HZ / 2);
        assert_eq!(s.units[0].heading, 0.);
        assert_eq!(s.units[0].battery.position, Emplacement::Fired);
        assert!(s.units[0].weapons[0].aim > 0);
    }
    assert!(order(&mut s, 1, Action::SmokeShell(target(-3.01))));
    s.step();
    assert!(matches!(
        s.units[0].battery.position,
        Emplacement::Packing(_)
    ));
    assert_eq!(s.units[0].weapons[0].aim, 0);
}

#[test]
fn shell_reports_respect_the_shortest_turn_across_north() {
    let mut s = deployed("sdf_tremor_cannon");
    s.units[0].heading = 179_f32.to_radians();
    assert!(order(&mut s, 1, Action::CounterBattery(true)));
    s.answer_incoming(0, target(-179.));
    advance(&mut s, HZ / 2);
    assert_eq!(s.units[0].battery.position, Emplacement::Fired);
    assert!(s.units[0].weapons[0].aim > 0);
    assert!(order(&mut s, 1, Action::Stop));
    s.answer_incoming(0, target(-177.));
    s.step();
    assert!(matches!(
        s.units[0].battery.position,
        Emplacement::Packing(_)
    ));
}

#[test]
fn trained_crew_times_keep_mortars_fast() {
    for (id, aim, pack) in [
        ("sdf_mortar_team", 2., 2.),
        ("vanguard_plasma_mortar", 2., 2.),
        ("vanguard_light_howitzer", 5., 4.5),
        ("sdf_light_howitzer", 5., 4.5),
        ("sdf_field_gun_heavy_lascannon", 5., 4.5),
        ("sdf_field_gun_bombast", 5.25, 5.25),
        ("vanguard_ion_battery", 6., 6.),
        ("vanguard_thunderhead", 7.5, 2.25),
        ("sdf_tremor_cannon", 9., 2.25),
        ("sdf_barrage_launcher", 7.5, 3.),
        ("sdf_vortex_missile", 10., 3.),
    ] {
        let u = &catalog().units[kind(id)];
        assert_eq!(u.weapons[0].aim, aim, "{id}");
        assert_eq!(u.deployment.unwrap().pack, pack, "{id}");
    }
    assert_eq!(
        catalog().units[kind("sdf_hwt_lascannon")].weapons[0].aim,
        2.5
    );
}

#[test]
fn a_gun_that_just_moved_turns_before_setting_up_without_packing_twice() {
    let mut s = deployed("vanguard_light_howitzer");
    s.units[0].after_move();
    let aim = target(45.);
    assert!(order(&mut s, 1, Action::SmokeShell(aim)));
    check_turn(&mut s, PI / 4.);
    let setup = s.units[0].setup_ticks();
    assert_eq!(s.units[0].battery.position, Emplacement::SettingUp(setup));
    advance(&mut s, setup - 1);
    assert_eq!(s.units[0].aim, 0);
    advance(&mut s, 5 * HZ - 1);
    assert!(s.units[0].shot.is_none());
    s.step();
    assert_eq!(s.units[0].shot, Some((s.tick, aim)));
}

#[test]
fn changing_sector_cannot_skip_or_restart_a_pack_in_progress() {
    let mut s = deployed("sdf_tremor_cannon");
    let pack = s.units[0].pack_ticks();
    assert!(order(&mut s, 1, Action::AttackGround(target(90.))));
    advance(&mut s, HZ);
    assert!(order(&mut s, 1, Action::Stop));
    let smoke = Action::SmokeShell(target(-90.));
    assert!(order(&mut s, 1, smoke));
    advance(&mut s, pack - HZ);
    assert_eq!(s.units[0].heading, 0.);
    assert_eq!(s.units[0].battery.position, Emplacement::Packing(1));
    s.step();
    assert!(s.units[0].heading < 0.);
    assert_eq!(s.units[0].orders, [smoke]);
}

#[test]
fn fixed_mortars_accept_small_corrections_without_a_turret_bearing() {
    for kind in ["sdf_mortar_team", "vanguard_plasma_mortar"] {
        let mut s = deployed(kind);
        assert!(order(&mut s, 1, Action::AttackGround(target(3.))));
        advance(&mut s, 2 * HZ);
        let gun = &s.units[0];
        assert!(gun.shot.is_some());
        assert_eq!(gun.heading, 0.);
        assert_eq!(gun.weapons[0].bearing, None);
    }
}

#[test]
fn turning_in_place_respects_pack_turn_setup_and_stop() {
    let mut s = deployed("sdf_tremor_cannon");
    let gun = &s.units[0];
    let pack = gun.pack_ticks();
    let setup = gun.setup_ticks();
    let face = Action::Face(Facing::Heading(PI / 2.));
    assert!(order(&mut s, 1, face));
    advance(&mut s, pack);
    assert_eq!(s.units[0].heading, 0.);
    s.step();
    assert!(s.units[0].heading > 0. && s.units[0].heading < PI / 2.);
    assert!(order(&mut s, 1, Action::Stop));
    let paused = s.units[0].heading;
    advance(&mut s, HZ);
    assert_eq!(s.units[0].heading, paused);
    assert!(order(&mut s, 1, face));
    check_turn(&mut s, PI / 2.);
    assert_eq!(s.units[0].battery.position, Emplacement::SettingUp(setup));
    advance(&mut s, setup);
    let gun = &s.units[0];
    assert_eq!(gun.pos, [0., 0.]);
    assert!((gun.heading - PI / 2.).abs() < 1e-5);
    assert_eq!(gun.battery.position, Emplacement::Ready);
    assert!(gun.orders.is_empty() && gun.shot.is_none());
}

#[test]
fn queued_fast_move_unhitches_and_faces_the_drag_before_setting_up() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    s.units[1].timers = vec![0.];
    assert!(order(&mut s, 1, Action::Unload));
    let shot = Action::AttackGround([-1200., 0.]);
    assert!(order(&mut s, 2, shot));
    let dest = [-1800., 0.];
    let heading = PI / 2.;
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 2,
            movement: Travel::Fast,
            dest,
            heading,
            queue: true
        }
    ));
    assert_eq!(
        s.units[1].orders,
        [
            shot,
            Action::Mount(1),
            Action::Fast(dest),
            Action::Face(Facing::Heading(heading))
        ]
    );
    let mut towed = false;
    for _ in 0..70 * HZ {
        s.step();
        let gun = &s.units[1];
        towed |= gun.hitched();
        if towed && gun.present() {
            assert!(!matches!(gun.battery.position, Emplacement::Packing(_)));
            if gun.battery.ready() {
                assert_eq!(gun.ammo[0], 15);
                assert!(gun.orders.is_empty());
                assert!(distance(gun.pos, dest) < 30.);
                assert!(((gun.heading - heading + PI).rem_euclid(2. * PI) - PI).abs() < 1e-5);
                return;
            }
        }
    }
    panic!("the gun never deployed");
}

#[test]
fn invalid_facing_orders_leave_the_whole_plan_intact() {
    let mut s = deployed("sdf_bastion_mbt");
    let dest = [-2200., 0.];
    let plan = |dest, heading| Order::MoveFacing {
        id: 1,
        movement: Travel::Normal,
        dest,
        heading,
        queue: true,
    };
    assert!(!s.apply(1, plan(dest, 1.)));
    assert!(!s.apply(0, plan(dest, f32::NAN)));
    assert!(!s.apply(0, plan([f32::NAN, 0.], 0.)));
    assert!(!order(
        &mut s,
        1,
        Action::Face(Facing::Heading(f32::INFINITY))
    ));
    assert!(s.units[0].orders.is_empty());
    for _ in 0..31 {
        assert!(s.command(0, &[1], Action::Move(dest), true));
    }
    let before = s.units[0].orders.clone();
    assert!(!s.apply(0, plan(dest, 1.)));
    assert_eq!(s.units[0].orders, before);
}

#[test]
fn fast_move_on_an_already_hitched_truck_faces_the_gun_at_dropoff() {
    let mut s = tactical_fixture(&["sdf_transport_truck", "sdf_light_howitzer"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].mounted = Some(1);
    assert!(s.apply(
        0,
        Order::MoveFacing {
            id: 1,
            movement: Travel::Fast,
            dest: [-1800., 0.],
            heading: PI / 2.,
            queue: false,
        }
    ));
    advance(&mut s, 45 * HZ);
    for u in &s.units {
        assert!(u.present() && u.orders.is_empty());
        assert!(
            u.heading.cos().abs() < 1e-5 && u.heading.sin() > 0.,
            "{} facing {}",
            u.id,
            u.heading
        );
    }
    assert!(s.units[1].battery.ready());
}
