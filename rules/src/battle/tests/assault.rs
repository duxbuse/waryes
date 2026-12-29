use super::*;

fn encounter(attacker: &str, defender: &str, gap: f32) -> State {
    let mut s = playing();
    let start = s.map().entries[0][0];
    for (team, name) in [attacker, defender].iter().enumerate() {
        let kind = kind(name);
        let data = &catalog().units[kind];
        s.units.push(Unit {
            id: team as u32 + 1,
            team,
            owner: team,
            kind,
            hp: data.hp,
            morale: 100.,
            pos: [start[0] + gap * team as f32, start[1]],
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; data.weapons.len()],
            weapons: vec![WeaponState::default(); data.weapons.len()],
            return_fire: team == 1,
            ..Default::default()
        });
    }
    s.next_id = 3;
    s
}

#[test]
fn rear_sticky_kills_a_full_bastion_after_the_fuse() {
    let mut s = encounter("vanguard_jetpack_assault", "sdf_bastion_mbt", 6.);
    assert!(s.command(0, &[1], Action::Attack(2), false));
    advance(&mut s, PLANT_TICKS);
    assert_eq!(s.units[0].sticky_ammo(), 1);
    s.units.remove(0);
    advance(&mut s, STICKY_FUSE_TICKS - 1);
    assert_eq!(s.units[0].hp, 32.);
    s.step();
    assert!(s.index(2).is_none());
    assert_eq!(s.kills, [1, 0]);
}

fn lane(s: &mut State, gap: f32, end: f32) -> Point {
    for x in (-4500..4000).step_by(70) {
        for y in (-4500..4000).step_by(70) {
            let start = [x as f32, y as f32];
            let goal = [start[0] + end, start[1]];
            if s.map().segment_open(start, goal)
                && s.clear_sight(start, goal)
                && s.map().segment_open(
                    [start[0] + gap, start[1] - 5.],
                    [start[0] + gap, start[1] + 5.],
                )
            {
                s.units[0].pos = start;
                s.units[1].pos = [start[0] + gap, start[1]];
                return goal;
            }
        }
    }
    panic!("no clear lane")
}

#[test]
fn front_and_side_bombs_are_survivable_and_facing_is_fixed_on_attachment() {
    for (angle, remaining) in [(PI, 28.), (PI / 2., 20.)] {
        let mut s = encounter("vanguard_spur", "sdf_bastion_mbt", 6.);
        s.units[1].heading = angle;
        assert!(order(&mut s, 1, Action::Attack(2)));
        advance(&mut s, PLANT_TICKS);
        assert_eq!(s.units[0].sticky_ammo(), 0);
        s.units[1].heading = 0.;
        s.units.remove(0);
        advance(&mut s, STICKY_FUSE_TICKS);
        assert_eq!(s.units[0].hp, remaining);
    }
}

#[test]
fn pulling_away_or_suppressing_a_planter_spares_the_charge() {
    let mut s = encounter("vanguard_spur", "sdf_bastion_mbt", 6.);
    assert!(order(&mut s, 1, Action::Attack(2)));
    advance(&mut s, PLANT_TICKS - 1);
    assert_eq!(s.units[0].close.planting, PLANT_TICKS - 1);
    s.units[0].morale = 10.;
    s.step();
    assert_eq!(s.units[0].close.planting, 0);
    s.units[0].morale = 100.;
    advance(&mut s, PLANT_TICKS - 1);
    s.units[1].pos[0] += 6.;
    s.step();
    assert_eq!(s.units[0].close.planting, 0);
    assert_eq!(s.units[0].sticky_ammo(), 1);
    assert_eq!(s.units[1].close.fuse, 0);
}

#[test]
fn jumps_and_close_attacks_turn_at_the_units_rated_speed() {
    for (name, gap) in [("vanguard_jetpack_squad", 80.), ("vanguard_spur", 6.)] {
        let mut s = encounter(name, "sdf_militia", gap);
        lane(&mut s, gap, 100.);
        s.units[0].heading = PI;
        assert!(order(&mut s, 1, Action::Attack(2)));
        s.step();
        if s.units[0].close.flight_ticks > 0 {
            s.step();
        }
        let u = &s.units[0];
        if u.data().wheeled() {
            assert_eq!(u.heading, PI, "a bike in contact cannot pivot");
            continue;
        }
        assert!(
            ((u.heading - PI).abs() - u.data().turn_rate(0) * STEP).abs() < 1e-5,
            "{name}"
        );
    }
}

#[test]
fn fast_move_jumps_again_after_five_seconds_and_finishes_the_route() {
    let mut s = encounter("vanguard_jetpack_squad", "sdf_militia", 6.);
    let end = lane(&mut s, 100., 380.);
    s.units.pop();
    assert!(order(&mut s, 1, Action::Fast(end)));
    let from = s.units[0].pos;
    assert_eq!(s.remaining_travel_ticks(&s.units[0]), Some(11 * HZ));
    s.step();
    assert_eq!(s.units[0].close.flight_ticks, JUMP_TICKS);
    assert_eq!(s.remaining_travel_ticks(&s.units[0]), Some(11 * HZ));
    advance(&mut s, JUMP_TICKS);
    assert!((distance(from, s.units[0].pos) - JUMP_RANGE).abs() < 0.1);
    advance(&mut s, JUMP_COOLDOWN - JUMP_TICKS - 1);
    assert_eq!(s.units[0].close.flight_ticks, 0);
    s.step();
    assert_eq!(s.units[0].close.flight_ticks, JUMP_TICKS);
    advance(&mut s, 10 * HZ);
    assert_eq!(s.units[0].pos, end);
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn a_jump_slams_locks_and_repeats_or_can_break_away() {
    let mut s = encounter("vanguard_jetpack_assault", "sdf_militia", 80.);
    let goal = lane(&mut s, 80., 180.);
    s.units[1].hp = 60.;
    assert!(order(&mut s, 1, Action::Attack(2)));
    advance(&mut s, 1 + JUMP_TICKS);
    assert_eq!(s.units[1].hp, 56.);
    assert!(s.units.iter().all(|u| u.close.engaged));
    let mut exit = s.clone();
    advance(&mut s, JUMP_COOLDOWN - JUMP_TICKS);
    assert_eq!(s.units[0].close.flight_ticks, JUMP_TICKS);
    assert!(s.units.iter().all(|u| u.close.engaged));
    let before = s.units[1].hp;
    advance(&mut s, JUMP_TICKS);
    assert!(s.units[1].hp < before);
    exit.units[0].close.jump_ready = 0;
    assert!(order(&mut exit, 1, Action::Fast(goal)));
    advance(&mut exit, JUMP_TICKS + 1);
    assert_eq!(exit.units[0].pos, goal);
    assert!(!exit.units[0].close.engaged);
}

#[test]
fn bikes_pass_through_on_fast_move_or_lock_on_attack() {
    let mut s = encounter("vanguard_spur", "sdf_militia", 55.);
    let end = lane(&mut s, 55., 110.);
    s.units[0].timers[0] = 99.;
    let mut pass = s.clone();
    assert!(order(&mut pass, 1, Action::Fast(end)));
    // Include the run-up before the charge and braking after the pass.
    advance(&mut pass, 6 * HZ);
    assert_eq!(pass.units[0].pos, end);
    assert_eq!(pass.units[1].hp, 11.);
    assert!(!pass.units[0].can_enter_building());
    assert!(!pass.units[0].can_board());
    assert!(order(&mut s, 1, Action::Attack(2)));
    for _ in 0..3 * HZ {
        if s.units[0].close.engaged {
            break;
        }
        s.step();
    }
    assert!(s.units.iter().all(|u| u.close.engaged));
    assert_eq!(s.units[1].hp, 11.);
    assert!(s.command(1, &[2], Action::Fast(end), false));
    advance(&mut s, HZ);
    assert!(s.index(2).is_none() || s.units[1].hp <= 1.);
}

#[test]
fn a_roof_breach_allows_opposing_garrisons_and_fights_inside() {
    let mut s = encounter("vanguard_jetpack_squad", "sdf_militia", 20.);
    let (b, site, p) = (0..s.map().site_count())
        .find_map(|b| {
            let site = s.building(b)?;
            let p = s.map().nearby_ground(site.pos)?;
            (distance(p, site.pos) < 120.).then_some((b, site, p))
        })
        .unwrap();
    s.units[0].pos = p;
    s.units[1].pos = site.pos;
    s.units[1].building = Some(b);
    s.units[0].close.jump_ready = HZ;
    assert!(order(&mut s, 1, Action::Garrison(b)));
    advance(&mut s, HZ - 1);
    assert_eq!(s.units[0].orders.first(), Some(&Action::Garrison(b)));
    assert_eq!(s.units[0].building, None);
    advance(&mut s, JUMP_TICKS + 1);
    assert!(
        s.units
            .iter()
            .all(|u| u.building == Some(b) && u.close.engaged)
    );
    assert_eq!(s.for_seat(1).units.len(), 2);
    assert_eq!(s.units[1].hp, 12.);
    advance(&mut s, 5 * HZ);
    assert!(s.index(2).is_none());
    assert_eq!(s.units[0].building, Some(b));
}

#[test]
fn infantry_dodge_approaching_tanks_unless_pinned_and_skimmers_never_ram() {
    for (mover, pinned, hp) in [
        ("sdf_bastion_mbt", false, 16.),
        ("sdf_bastion_mbt", true, 9.),
        ("vanguard_swift_skimmer_auto", true, 16.),
        ("sdf_bastion_mbt", false, 30.),
    ] {
        let vehicle = hp == 30.;
        let mut s = encounter(
            mover,
            if vehicle {
                "sdf_bastion_mbt"
            } else {
                "sdf_militia"
            },
            20.,
        );
        let end = lane(&mut s, 20., 40.);
        s.units[0].return_fire = true;
        if pinned {
            s.units[1].morale = 4.;
        }
        assert!(order(&mut s, 1, Action::Fast(end)));
        advance(&mut s, 4 * HZ);
        assert_eq!(s.units[1].hp, hp, "{mover} pinned {pinned}");
        if vehicle {
            assert_eq!(s.units[0].hp, 30.);
        }
    }
}

#[test]
fn cpu_charges_infantry_and_flanks_visible_armour_without_overwriting_planting() {
    for unit in ["vanguard_spur", "vanguard_jetpack_squad"] {
        let mut s = encounter(unit, "sdf_militia", 50.);
        lane(&mut s, 50., 100.);
        s.tick = HZ;
        s.think(0, 2);
        assert_eq!(s.units[0].orders.first(), Some(&Action::Attack(2)));
        let mut tank = encounter(unit, "sdf_bastion_mbt", 50.);
        lane(&mut tank, 50., 100.);
        tank.units[1].heading = PI;
        tank.tick = HZ;
        tank.think(0, 2);
        assert!(
            matches!(&tank.units[0].orders[..],[..,Action::Fast(p), Action::Attack(2)] if p[0]>tank.units[1].pos[0])
        );
        let mut planting = encounter(unit, "sdf_bastion_mbt", 6.);
        planting.tick = HZ;
        planting.think(0, 2);
        advance(&mut planting, HZ);
        planting.think(0, 2);
        assert_eq!(planting.units[0].close.planting, HZ);
    }
}

#[test]
fn melee_orders_work_with_empty_pistols_and_do_not_consume_the_saw() {
    for (target, gap) in [("sdf_militia", 7.), ("sdf_bastion_mbt", 6.)] {
        let mut s = encounter("vanguard_spur", target, gap);
        s.units[0].ammo[0] = 0;
        assert!(order(&mut s, 1, Action::Attack(2)));
        advance(&mut s, PLANT_TICKS);
        assert_eq!(s.units[0].ammo[1], 1);
        if target == "sdf_militia" {
            assert_eq!(s.units[1].hp, 12.);
        } else {
            assert!(s.units[1].close.fuse > s.tick);
        }
    }
}
