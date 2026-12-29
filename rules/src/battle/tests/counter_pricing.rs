//! Keep hidden launch sites separate from duels with periodic spotting.
use super::*;

const MATCHUPS: [(&str, &str, &str); 2] = [
    (
        "vanguard_light_howitzer",
        "vanguard_supply_transport",
        "sdf_tremor_cannon",
    ),
    (
        "sdf_light_howitzer",
        "sdf_transport_truck",
        "vanguard_thunderhead",
    ),
];

#[test]
fn backfield_batteries_can_answer_low_and_rising_shells_falling_kilometres_short() {
    for pair in MATCHUPS {
        let range = 9000.;
        for (short, enabled, expected) in [
            (3750., false, false),
            (7000., true, true),
            (3750., true, true),
            (600., true, true),
        ] {
            let mut s = batteries(pair, range, 1);
            s.enable_combat_feedback();
            if !enabled {
                assert!(s.command(1, &[2, 4, 6], Action::CounterBattery(false), false));
            }
            let [x, z] = s.units[0].pos;
            assert!(order(
                &mut s,
                1,
                Action::AttackGround([x + range - short, z])
            ));
            let mut sightings = 0;
            let mut replied = false;
            for _ in 0..45 * HZ {
                s.step();
                assert!(s.units.iter().all(|u| !s.visible(u)));
                if s.units.iter().any(|u| u.team == 1 && u.shot.is_some()) {
                    replied = true;
                    break;
                }
                for trace in s.shell_sightings(1) {
                    if sightings == 0 && short >= 3750. {
                        let [x, y, z] = trace.position;
                        assert!(!s.observes_ground(1, [x, z]));
                        assert!(trace.direction[1] > 0. && y < s.map().height([x, z]) + 100.);
                        let view = s.for_seat(1);
                        assert!(view.shells.contains(&trace));
                        assert!(view.units.iter().all(|u| u.team == 1));
                    }
                    sightings += 1;
                }
            }
            assert_eq!(sightings > 0, expected, "{pair:?} {short}");
            assert_eq!(replied, expected, "{pair:?} {short}");
        }
    }
}

#[test]
fn counter_battery_respects_the_exact_range_limit_of_a_reported_launch() {
    let mut s = batteries(MATCHUPS[0], 10_000., 1);
    let [x, z] = s.units[0].pos;
    s.answer_incoming(1, [x - 1., z]);
    assert!(s.units[3].orders.is_empty());
    s.answer_incoming(1, [x, z]);
    assert_eq!(s.units[3].orders, [Action::AttackGround([x, z])]);
}

#[test]
fn observers_restore_normal_or_guided_counter_battery_spread() {
    let mut s = tactical_fixture(&["vanguard_light_howitzer", "vanguard_infantry"]);
    let origin = [-7217., 8.];
    s.units[0].pos = [-2200., 0.];
    s.units[1].pos = origin;
    let gun = &s.units[0];
    assert!(s.observes_ground(gun.team, origin));
    let regular = s.shell_spread(gun, 0, origin, false);
    assert_eq!(s.shell_spread(gun, 0, origin, true), regular);
    s.units[1].kind = kind("sdf_scout_walker");
    let gun = &s.units[0];
    let guided = gun.data().weapons[0].artillery.unwrap().min_spread;
    assert!(guided < regular);
    assert_eq!(s.shell_spread(gun, 0, origin, true), guided);
}

#[test]
fn mobile_tracked_guns_can_survive_one_blind_light_battery_reply() {
    for pair in MATCHUPS {
        let mut destroyed = 0;
        for seed in 1..=192 {
            let mut s = batteries(pair, 3000., seed);
            let [x, z] = s.units[0].pos;
            let remaining = s.units[1].ammo[0] - s.units[1].volley_size();
            assert!(order(&mut s, 1, Action::CounterBattery(false)));
            assert!(order(&mut s, 1, Action::AttackGround([x + 2000., z])));
            for _ in 0..25 * HZ {
                if s.tick.is_multiple_of(HZ / 2) {
                    s.relocate_batteries(0);
                }
                s.step();
                assert!(s.units.iter().all(|u| !s.visible(u)));
            }
            for gun in s.units.iter().filter(|u| u.team == 1 && u.is_battery()) {
                assert_eq!(gun.ammo[0], remaining);
            }
            assert!(s.pending_shells.is_empty());
            destroyed += usize::from(s.index(1).is_none());
        }
        // A gun now has to accelerate off the firing site. Keep at
        // least 55% of the tracked guns alive across both seed batches.
        assert!((10..=86).contains(&destroyed), "{pair:?}: {destroyed}/192");
    }
}

#[test]
fn three_light_guns_with_spotters_usually_beat_a_spotted_tracked_gun() {
    // Keep the original firing distances fixed. Moving the batteries farther
    // apart also moves the crews to different terrain and adds flight time.
    for (pair, original) in MATCHUPS.into_iter().zip([7700., 8100.]) {
        // At the new range limit, test the firepower trade separately
        // from the extra time a moving gun has to evade incoming fire.
        let edge = catalog().units[kind(pair.0)].weapons[0].range - 100.;
        for (range, relocate) in [(original, true), (edge, false)] {
            let wins = (1..=48)
                .filter(|&seed| spotted_light_battery_wins(pair, range, seed, relocate))
                .count();
            assert!(wins > 24, "{pair:?} at {range} m won {wins}/48");
        }
    }
}

fn batteries((light, truck, tracked): (&str, &str, &str), range: f32, seed: u32) -> State {
    let mut s = tactical_fixture(&[tracked, light, truck, light, truck, light, truck]);
    s.rng = seed * 113;
    let x = -7217.;
    let z = (seed as f32 * 17.).rem_euclid(50.) - 25.;
    s.units[0].pos = [x, z];

    // One hit must not catch the other crews. Each has its own idle truck.
    let (crews, _) = s.units[1..7].as_chunks_mut::<2>();
    for ([gun, tow], offset) in crews.iter_mut().zip([-150., 0., 150.]) {
        gun.pos = [x + range, z + offset];
        tow.pos = [x + range + 10.5, z + offset];
        gun.last_tow = Some(tow.id);
    }
    for (i, u) in s.units.iter_mut().enumerate() {
        u.team = usize::from(i != 0);
        u.owner = u.team;
        u.hp = u.data().hp;
        u.timers = vec![0.; u.ammo.len()];
        u.heading = if u.team == 0 { 0. } else { PI };
        u.return_fire = !u.can_counter_battery();
    }
    assert!(s.command(0, &[1], Action::CounterBattery(true), false));
    assert!(s.command(1, &[2, 4, 6], Action::CounterBattery(true), false));
    s
}

fn spotted_light_battery_wins(
    pair: (&str, &str, &str),
    range: f32,
    seed: u32,
    relocate: bool,
) -> bool {
    let mut s = batteries(pair, range, seed);
    let [x, z] = s.units[0].pos;
    for (team, position) in [(1, x + 250.), (0, x + range - 250.)] {
        let observer = kind("sdf_falcon_gunship_rotary");
        s.units.push(Unit {
            id: s.units.len() as u32 + 1,
            team,
            owner: team,
            kind: observer,
            hp: catalog().units[observer].hp,
            morale: 100.,
            pos: [position, z],
            return_fire: true,
            ..Default::default()
        });
    }
    assert!(
        s.units
            .iter()
            .filter(|u| u.is_battery())
            .all(|u| s.visible(u))
    );
    // Six passes allow the light crews to spend their full ammunition load.
    // Resolve incoming shells before counting survivors, including hitched guns.
    for _ in 0..6 {
        for (position, seconds) in [(z, 12), (8000., 33)] {
            for u in s.units.iter_mut().filter(|u| u.can_fly()) {
                u.pos[1] = position;
            }
            for _ in 0..seconds * HZ {
                if relocate && s.tick.is_multiple_of(HZ / 2) {
                    s.relocate_batteries(0);
                    s.relocate_batteries(1);
                }
                s.step();
            }
        }
        let alive = |team| {
            s.units
                .iter()
                .any(|u| u.team == team && u.is_battery() && u.alive())
        };
        if !alive(0) || !alive(1) {
            return alive(1);
        }
    }
    false
}
