use super::*;
use Action::*;

#[test]
fn every_artillery_battery_has_an_inclusive_ten_percent_minimum() {
    for data in catalog()
        .units
        .iter()
        .filter(|u| u.deployment.is_some() && u.weapons[0].artillery.is_some())
    {
        let w = &data.weapons[0];
        let mut s = tactical_fixture(&[&data.id]);
        let gun = &mut s.units[0];
        gun.pos = [0., 0.];
        gun.timers = vec![0.; gun.ammo.len()];
        let edge = [w.range / 10., 0.];
        let inside = [edge[0] - 1., 0.];
        assert!(!order(&mut s, 1, AttackGround(inside)), "{}", data.id);
        assert!(s.units[0].orders.is_empty());
        if w.smoke.is_some() {
            assert!(!order(&mut s, 1, SmokeShell(inside)));
            assert!(order(&mut s, 1, SmokeShell(edge)));
        }
        assert!(order(&mut s, 1, AttackGround(edge)));
        advance(&mut s, 15 * HZ);
        assert_eq!(s.units[0].shot.unwrap().1, edge, "{}", data.id);
    }
}

#[test]
fn minimum_range_applies_to_shell_reports_and_to_spotted_batteries() {
    let mut s = tactical_fixture(&["sdf_tremor_cannon", "sdf_mortar_team"]);
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = [-2050., 0.];
    s.units[1].owner = 1;
    s.units[1].team = 1;
    assert!(order(&mut s, 1, CounterBattery(true)));
    s.answer_incoming(0, [-201., 0.]);
    assert!(s.units[0].orders.is_empty());
    assert!(s.visible(&s.units[1]));
    s.counter_battery(0);
    assert!(s.units[0].orders.is_empty());
    s.answer_incoming(0, [-200., 0.]);
    assert_eq!(s.units[0].orders, [AttackGround([-200., 0.])]);
}

#[test]
fn a_queued_mission_uses_the_firing_position_and_rechecks_on_arrival() {
    let mut s = tactical_fixture(&["sdf_light_howitzer"]);
    s.units[0].pos = [-1800., 0.];
    s.units[0].timers = vec![0.];
    let target = [-850., 0.];
    assert!(order(&mut s, 1, Move([-1900., 0.])));
    assert!(s.command(0, &[1], AttackGround(target), true));
    advance(&mut s, 60 * HZ);
    assert_eq!(s.units[0].shot.unwrap().1, target);
    let mut s = tactical_fixture(&["sdf_light_howitzer"]);
    s.units[0].pos = [-1800., 0.];
    s.units[0].timers = vec![0.];
    s.units[0].orders = vec![AttackGround(target), Move([-1900., 0.])];
    s.step();
    assert_eq!(s.units[0].orders, [Move([-1900., 0.])]);
    assert!(s.units[0].shot.is_none() && s.units[0].aim == 0);
}

#[test]
fn close_defence_keeps_direct_fire_and_disables_the_secondary_mortar() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    let u = &mut s.units[0];
    u.pos = [-2200., 0.];
    u.timers = vec![0.; u.ammo.len()];
    let stock = u.ammo[1];
    let target = [-2100., 0.];
    assert!(order(&mut s, 1, AttackGround(target)));
    advance(&mut s, 12 * HZ);
    assert!(s.units[0].shot.is_some());
    assert_eq!(s.units[0].ammo[1], stock);
    assert_eq!(s.units[0].smoke_mount(target), None);
}

#[test]
fn only_the_mortar_in_a_mixed_selection_accepts_a_short_mission() {
    for action in [SmokeShell([-1200., 0.]), AttackGround([-1200., 0.])] {
        let mut s = tactical_fixture(&["sdf_mortar_team", "sdf_tremor_cannon"]);
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = [-2200., 50.];
        assert!(s.command(0, &[1, 2], action, false));
        assert_eq!(s.units[0].orders, [action]);
        assert!(s.units[1].orders.is_empty());
    }
}

#[test]
fn a_tank_with_only_mortar_rounds_does_not_advance_on_a_too_close_target() {
    let mut s = tactical_fixture(&["sdf_behemoth"]);
    let gun = &mut s.units[0];
    gun.pos = [-2200., 0.];
    gun.ammo.fill(0);
    gun.ammo[1] = 2;
    assert!(!order(&mut s, 1, AttackGround([-2100., 0.])));
}

#[test]
fn cpu_passes_over_a_close_commander_for_a_legal_fire_mission() {
    let mut s = tactical_fixture(&[
        "sdf_tremor_cannon",
        "sdf_scout_walker",
        "vanguard_command_squad",
        "sdf_mortar_team",
    ]);
    s.units[0].pos = [-2200., -2000.];
    s.units[1].pos = [-2200., 0.];
    let aim = [-2200., 180.];
    for (i, pos) in [[-2200., -150.], aim].into_iter().enumerate() {
        let u = &mut s.units[i + 2];
        u.pos = pos;
        u.team = 1;
        u.owner = 1;
        assert!(s.visible(&s.units[i + 2]));
    }
    s.bot(0);
    assert_eq!(s.units[0].orders, [AttackGround(aim)]);
}
