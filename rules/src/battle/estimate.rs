//! Gate-to-target estimates use the mover and its real route. Traffic,
//! fighting and player retasking after dispatch are deliberately excluded.
use super::*;
use catalog::Card;
use movement::{Traffic, hover_speed_factor, steering::facing_at, wheels};

const PREVIEW_METRES: f32 = 250.;
const PREVIEW_TICKS: u32 = 120 * HZ;

fn heading_gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(2. * PI) - PI
}

impl Card {
    pub(super) fn top_speed_mps(self) -> f32 {
        let mover = &catalog().units[self.transport.unwrap_or(self.unit)];
        mover.road_mps().max(mover.field_mps()) * mover.speed_factor(self.veterancy)
    }
}

fn ticks_at_pace(metres: f32, pace: f32, reverse: bool) -> Option<u32> {
    let speed = if reverse { pace * 0.5 } else { pace };
    let ticks = metres / speed * HZ as f32;
    ticks.is_finite().then(|| ticks.ceil() as u32)
}

pub(super) fn travel_ticks(
    map: &maps::Map,
    start: Point,
    end: Point,
    card: Card,
    movement: Travel,
) -> Option<u32> {
    if start == end {
        return Some(0);
    }
    let kind = card.transport.unwrap_or(card.unit);
    let mover = &catalog().units[kind];
    let heading = if start[0] > 0. { PI } else { 0. };
    let estimate = |path: &[Point]| {
        let u = Unit {
            kind,
            veterancy: card.veterancy,
            pos: start,
            heading,
            path: path.to_vec(),
            orders: vec![movement.order_at(end)],
            ..Default::default()
        };
        route_ticks(map, u, movement)
    };
    if mover.can_fly() {
        return estimate(&[end]);
    }
    if mover.speed <= 0. {
        return None;
    }
    let field_cost = if movement == Travel::Fast {
        mover.road / mover.speed
    } else {
        1.
    };
    map.reinforcement_ticks(
        start,
        end,
        field_cost,
        (kind, card.veterancy),
        movement == Travel::Reverse,
        estimate,
    )
}

// Integrate a long leg as an accelerate/cruise/brake profile. Road and
// field samples give its effective cruise speed. Tight manoeuvres that need
// a pivot or change of gear use the actual driver until the way opens.
fn long_leg(
    map: &maps::Map,
    u: &mut Unit,
    goal: Point,
    reverse: bool,
    finish: Option<f32>,
) -> Option<u32> {
    let mover = u.data();
    // Keep the braking turn for the tick preview. Hovercraft turn
    // throughout the approach in either gear, changing lateral speed.
    let mut exit = u.tracked_turn.and_then(|turn| turn.straight_exit());
    if mover.hovers() && finish.is_some() {
        let end = glam::Vec2::from(goal);
        let from = glam::Vec2::from(u.pos);
        if end.distance(from) <= 2. * PREVIEW_METRES {
            return None;
        }
        exit = Some((end.move_towards(from, PREVIEW_METRES).into(), f32::INFINITY));
    }
    let goal = exit.map_or(goal, |(point, _)| point);
    let length = distance(u.pos, goal);
    let target = (goal[1] - u.pos[1]).atan2(goal[0] - u.pos[0]);
    let rear = if reverse { PI } else { 0. };
    let bearing = u.heading + rear;
    let gap = heading_gap(bearing, target);
    if (mover.tracked() || mover.hovers() && (!reverse || finish.is_some()))
        && gap.abs() > mover.turn_rate(u.veterancy) * STEP
    {
        return None;
    }
    let mut road = mover.road_mps() * mover.speed_factor(u.veterancy);
    if reverse {
        road *= if mover.hovers() {
            hover_speed_factor(gap.sin().abs(), true)
        } else {
            0.5
        };
    }
    let (motion, path) = if mover.wheeled() {
        let radius = mover.min_turn_radius_m();
        let cruise = if map.paved(u.pos) {
            road
        } else {
            road * mover.speed / mover.road
        };
        let mut motion = wheels::Dynamics::wheeled(
            mover,
            u.veterancy,
            u.drive_speed,
            cruise,
            goal,
            u.path.get(1).copied(),
        );
        motion.end = motion.end.max(u.through_speed(goal, cruise));
        let path = finish
            .and_then(|end| wheels::fastest(map, u.pos, bearing, goal, end + rear, radius, motion))
            .or_else(|| wheels::plan(map, u.pos, bearing, goal, None, radius))?;
        // The entry arc can move the straight off a road or onto it.
        // Measure the tangent itself, especially after turning around.
        let mut pos = u.pos;
        for arc in path.segments {
            let (to, _) = arc.advance(pos, u.heading + rear, arc.length);
            if arc.turn == 0. && to != pos {
                let straight_cost = map.travel_cost(pos, &[to], mover.road / mover.speed);
                motion.cruise = road * arc.length / straight_cost;
            }
            pos = to;
            u.heading += arc.turn;
        }
        (motion, path)
    } else {
        let cruise = if mover.helicopter {
            road
        } else {
            road * length / map.travel_cost(u.pos, &[goal], mover.road / mover.speed)
        };
        let acceleration = mover.acceleration(u.veterancy);
        let motion = wheels::Dynamics {
            start: u.drive_speed,
            cruise,
            corner: 0.,
            acceleration,
            braking: mover.braking(u.veterancy),
            end: exit.map_or_else(
                || u.through_speed(goal, cruise),
                |(_, speed)| {
                    let reachable = (u.drive_speed.powi(2) + 2. * acceleration * length).sqrt();
                    speed.min(cruise).min(reachable)
                },
            ),
        };
        let mut path = wheels::Path::default();
        path.segments[0].length = length;
        if !reverse || !u.can_strafe() || finish.is_some() {
            u.heading = target - rear;
        }
        (motion, path)
    };
    let seconds = motion.seconds(path);
    u.pos = goal;
    u.drive_speed = motion.end;
    u.wheel_route = None;
    u.movement_residual = [0.; 2];
    if exit.is_none() {
        u.tracked_turn = None;
        u.path.remove(0);
    }
    Some((seconds * HZ as f32).ceil() as u32)
}

fn route_ticks(map: &maps::Map, mut u: Unit, movement: Travel) -> Option<u32> {
    let goal = *u.path.last()?;
    let mover = u.data();
    let reverse = movement == Travel::Reverse;
    if u.plane() {
        let metres = std::iter::once(&u.pos)
            .chain(&u.path)
            .zip(&u.path)
            .map(|(&from, &to)| distance(from, to))
            .sum();
        return ticks_at_pace(metres, mover.road_mps(), reverse);
    }
    if mover.speed <= 0. {
        return None;
    }
    if mover.acceleration_mps2 == 0. {
        let cost = map.travel_cost(u.pos, &u.path, mover.road / mover.speed);
        return ticks_at_pace(
            cost,
            mover.road_mps() * mover.speed_factor(u.veterancy),
            reverse,
        );
    }

    // The caller counts takeoff and gun pack-up separately. Preserve the
    // current speed, crew, cached turn, route and any queued facing.
    u.landing_ticks = 0;
    u.battery.position = Emplacement::Ready;
    let finish = match u.orders.get(1) {
        Some(Action::Face(facing)) => facing_at(goal, *facing),
        _ => None,
    };
    let traffic = Traffic::default();
    let mut ticks = 0u32;
    if u.braking {
        while u.braking {
            u.brake(map, &traffic);
            ticks = ticks.checked_add(1)?;
        }
        u.path = if mover.helicopter {
            vec![goal]
        } else {
            let cost = if movement == Travel::Fast {
                mover.road / mover.speed
            } else {
                1.
            };
            map.route_with_field_cost(u.pos, goal, cost)
        };
        u.path.last()?;
    }
    while let Some(&to) = u.path.first() {
        let following = u.path.len();
        let face = finish.filter(|_| following == 1);
        // Let the tracked driver plan any curved stop first. A straight
        // arrival leaves no cached turn, even with a requested heading.
        let plan_turn = mover.tracked() && face.is_some();
        // Only the short approach needs individual ticks. Bound the
        // preview if a moving obstacle has left the route impassable.
        for step in 0..PREVIEW_TICKS {
            if (!plan_turn || step > 0)
                && step.is_multiple_of(HZ / 4)
                && distance(u.pos, to) > PREVIEW_METRES
                && let Some(time) = long_leg(map, &mut u, to, reverse, face)
            {
                ticks = ticks.checked_add(time)?;
            } else {
                u.drive(map, reverse, &traffic);
                ticks = ticks.checked_add(1)?;
            }
            if u.path.len() != following || u.path.first() != Some(&to) {
                break;
            }
        }
        if u.path.len() == following && u.path.first() == Some(&to) {
            return None;
        }
    }
    if let Some(heading) = finish {
        let gap = heading_gap(u.heading, heading);
        if gap.abs() > 0.00005 && mover.wheeled() {
            // At the map edge a reversing approach can require a separate
            // forward manoeuvre anchored on the destination.
            u.orders.remove(0);
            u.path.push(goal);
            for _ in 0..PREVIEW_TICKS {
                u.drive(map, false, &traffic);
                ticks = ticks.checked_add(1)?;
                if u.path.is_empty() {
                    return Some(ticks);
                }
            }
            return None;
        } else if gap.abs() > 0.00005 {
            let turn = (gap.abs() / (mover.turn_rate(u.veterancy) * STEP)).ceil() as u32;
            ticks = ticks.checked_add(turn)?;
        }
    }
    Some(ticks)
}

// A travel jump replaces the walking route on every landing. Estimate
// unobstructed flight and field pace between launches, including the first
// partial cooldown. Filtered clients do not receive the private landing point.
fn jump_travel_ticks(u: &Unit, goal: Point, now: u32) -> Option<u32> {
    let pace = u.data().field_mps() * u.data().speed_factor(u.veterancy);
    let mut elapsed = u.close.flight_ticks;
    let mut remaining = distance(u.pos, goal) - JUMP_RANGE * elapsed as f32 / JUMP_TICKS as f32;
    let mut wait = u
        .close
        .jump_ready
        .saturating_sub(now.saturating_add(elapsed));
    while remaining > 0. {
        let walk = ticks_at_pace(remaining, pace, false)?;
        if walk <= wait {
            return elapsed.checked_add(walk);
        }
        remaining -= wait as f32 * pace * STEP;
        if remaining < assault::MIN_TRAVEL_JUMP {
            return elapsed.checked_add(walk);
        }
        elapsed += wait + JUMP_TICKS;
        remaining -= JUMP_RANGE;
        wait = JUMP_COOLDOWN - JUMP_TICKS;
    }
    Some(elapsed)
}

impl State {
    /// Time remaining on this order alone. Keep the actual waypoints, including
    /// any road detours, and ignore future combat or traffic delays.
    pub fn remaining_travel_ticks(&self, u: &Unit) -> Option<u32> {
        if !u.present() {
            return None;
        }
        if let Some(&Action::Fast(goal)) = u.orders.first()
            && u.data().jump_pack()
            && (u.close.flight_ticks > 0 || !u.path.is_empty())
        {
            return jump_travel_ticks(u, goal, self.tick);
        }
        if u.path.is_empty() {
            return None;
        }
        let movement = match u.orders.first()? {
            Action::Move(_) | Action::UnloadAt(_) => Travel::Normal,
            Action::Fast(_) => Travel::Fast,
            Action::Reverse(_) => Travel::Reverse,
            _ => return None,
        };
        let mover = u.data();
        let travel = route_ticks(self.map(), u.clone(), movement)?;
        let pack = match u.battery.position {
            Emplacement::Fired => u.pack_ticks(),
            Emplacement::Packing(t) => t,
            _ => 0,
        };
        let ticks = travel.checked_add(u.landing_ticks)?.checked_add(pack)?;
        if u.plane()
            && u.fuel_left(self.tick).saturating_sub(ticks)
                <= mover.flight_reserve_ticks(u.team, *u.path.last()?, self.map().size)
        {
            return None;
        }
        Some(ticks)
    }

    /// Estimated destination tick for a queued reinforcement, including the
    /// gate wait. The delivery's own tick is when it first enters the map.
    pub fn delivery_arrival_tick(&self, d: &Delivery) -> Option<u32> {
        if d.owner >= 2 + self.cpu.len() || self.side(d.owner) != d.team {
            return None;
        }
        let card = *self.account(d.owner).0.cards.get(d.card)?;
        let map = self.map();
        let start = *map.entries[d.team].get(d.gate)?;
        let ticks = travel_ticks(map, start, d.pos, card, d.movement)?;
        let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
        if mover.category == "AIR"
            && mover.fuel_ticks().saturating_sub(ticks)
                <= mover.flight_reserve_ticks(d.team, d.pos, map.size)
        {
            return None;
        }
        d.tick.checked_add(ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_arrival(map: &maps::Map, mut u: Unit, reverse: bool, eta: u32, tolerance: u32) {
        let goal = *u.path.last().unwrap();
        let mut elapsed = 0;
        while !u.path.is_empty() && elapsed < 20 * 60 * HZ {
            u.move_tick(map, reverse);
            elapsed += 1;
        }
        assert_eq!(u.pos, goal);
        assert!(
            eta.abs_diff(elapsed) < tolerance,
            "{} reverse {reverse}, estimate {eta}, actual {elapsed}",
            u.data().id
        );
    }

    #[test]
    fn long_route_estimates_match_elite_acceleration_and_braking() {
        let s = State::default();
        let goal = [-8600., 0.];
        for id in ["sdf_behemoth", "sdf_command_rover", "sdf_grav_lander"] {
            let kind = catalog().units.iter().position(|d| d.id == id).unwrap();
            let u = Unit {
                kind,
                veterancy: 2,
                hp: 10.,
                pos: [-9000., 0.],
                orders: vec![Action::Fast(goal)],
                path: vec![goal],
                ..Default::default()
            };
            let eta = s.remaining_travel_ticks(&u).unwrap();
            check_arrival(s.map(), u, false, eta, 3);
        }
    }

    #[test]
    fn active_vehicle_eta_counts_acceleration_braking_and_final_facing() {
        let s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        let start = [-8000., 0.];
        let goal = [-7900., 0.];
        let mut u = Unit {
            kind,
            pos: start,
            hp: 10.,
            orders: vec![Action::Fast(goal)],
            path: vec![goal],
            ..Default::default()
        };
        let stopped = s.remaining_travel_ticks(&u).unwrap();
        let cruise = ticks_at_pace(distance(start, goal), u.data().road_mps(), false).unwrap();
        assert!(stopped > cruise);
        check_arrival(s.map(), u.clone(), false, stopped, 2);
        u.drive_speed = 10.;
        let moving = s.remaining_travel_ticks(&u).unwrap();
        assert!(moving < stopped && moving > cruise);
        check_arrival(s.map(), u.clone(), false, moving, 2);
        let faced = check_tank_facing(&s, u, 2);
        assert!(faced > moving && faced < moving + 6 * HZ);
    }

    fn check_tank_facing(s: &State, mut u: Unit, tolerance: u32) -> u32 {
        let goal = *u.path.last().unwrap();
        let facing = Facing::Heading(PI / 2.);
        u.orders.push(Action::Face(facing));
        let eta = s.remaining_travel_ticks(&u).unwrap();
        let mut elapsed = 0;
        while !u.path.is_empty() && elapsed < 90 * HZ {
            u.move_tick(s.map(), false);
            elapsed += 1;
        }
        assert_eq!(u.pos, goal);
        assert!(u.heading > 0.);
        while elapsed < 90 * HZ {
            elapsed += 1;
            if u.turn_to_face(facing) {
                break;
            }
        }
        assert!(heading_gap(u.heading, PI / 2.).abs() < 1e-5);
        assert!(
            eta.abs_diff(elapsed) < tolerance,
            "estimated {eta} actual {elapsed}"
        );
        eta
    }

    #[test]
    fn long_straight_eta_with_matching_facing_is_not_bound_by_the_short_preview() {
        let s = State::default();
        let goal = [-3000., 9950.];
        let u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_behemoth")
                .unwrap(),
            pos: [-6000., 9950.],
            hp: 10.,
            orders: vec![Action::Fast(goal), Action::Face(Facing::Heading(0.))],
            path: vec![goal],
            ..Default::default()
        };
        let eta = s.remaining_travel_ticks(&u).unwrap();
        assert!(eta > PREVIEW_TICKS);
        check_arrival(s.map(), u, false, eta, HZ);
    }

    #[test]
    fn long_tank_eta_includes_turning_while_braking() {
        let s = State::default();
        let goal = [-5500., 9950.];
        for drive_speed in [0., 10.] {
            let u = Unit {
                kind: catalog()
                    .units
                    .iter()
                    .position(|u| u.id == "sdf_behemoth")
                    .unwrap(),
                pos: [-6000., 9950.],
                hp: 10.,
                drive_speed,
                orders: vec![Action::Fast(goal)],
                path: vec![goal],
                ..Default::default()
            };
            check_tank_facing(&s, u, HZ / 4);
        }
    }

    #[test]
    fn wheeled_eta_counts_a_separate_turn_when_reversing_up_to_the_map_edge() {
        let s = State::default();
        let goal = [-6000., 9999.];
        let mut u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_wheeled_apc_mk1")
                .unwrap(),
            pos: [-5900., 9999.],
            hp: 10.,
            orders: vec![
                Action::Reverse(goal),
                Action::Face(Facing::Heading(PI / 2.)),
            ],
            path: vec![goal],
            ..Default::default()
        };
        let eta = s.remaining_travel_ticks(&u).unwrap();
        let mut elapsed = 0;
        for reverse in [true, false] {
            while !u.path.is_empty() && elapsed < 60 * HZ {
                u.move_tick(s.map(), reverse);
                elapsed += 1;
            }
            assert_eq!(u.pos, goal);
            if reverse {
                assert!(u.heading.abs() < 0.001);
                u.orders.remove(0);
                u.path.push(goal);
            }
        }
        assert!((u.heading - PI / 2.).cos() > 0.999);
        assert!(
            eta.abs_diff(elapsed) < 2,
            "estimated {eta} actual {elapsed}"
        );
    }

    #[test]
    fn long_hover_eta_accounts_for_strafing_into_the_requested_facing() {
        let s = State::default();
        let goal = [-5000., 9950.];
        for movement in [Travel::Fast, Travel::Reverse] {
            let u = Unit {
                kind: catalog()
                    .units
                    .iter()
                    .position(|u| u.id == "vanguard_outrider")
                    .unwrap(),
                pos: [-6000., 9950.],
                hp: 10.,
                orders: vec![
                    movement.order_at(goal),
                    Action::Face(Facing::Heading(PI / 2.)),
                ],
                path: vec![goal],
                ..Default::default()
            };
            let eta = s.remaining_travel_ticks(&u).unwrap();
            check_arrival(s.map(), u, movement == Travel::Reverse, eta, HZ / 4);
        }
    }

    #[test]
    fn live_etas_include_pivots_and_driven_loops_in_both_gears() {
        let s = State::default();
        for id in ["sdf_behemoth", "sdf_wheeled_apc_mk1"] {
            let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
            for reverse in [false, true] {
                let goal = if reverse {
                    [-5950., 9995.]
                } else {
                    [-6050., 9995.]
                };
                let u = Unit {
                    kind,
                    pos: [-6000., 9995.],
                    hp: 10.,
                    orders: vec![if reverse {
                        Action::Reverse(goal)
                    } else {
                        Action::Fast(goal)
                    }],
                    path: vec![goal],
                    ..Default::default()
                };
                let eta = s.remaining_travel_ticks(&u).unwrap();
                check_arrival(s.map(), u, reverse, eta, HZ / 4);
            }
        }
    }

    #[test]
    fn hover_etas_allow_for_sideways_travel_and_turning_across_waypoints() {
        let s = State::default();
        for (kind, mover) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.hovers())
        {
            let card = Card {
                unit: kind,
                transport: None,
                quantity: 1,
                veterancy: 2,
            };
            let start = [-6000., 9995.];
            let end = [-6000., 9955.];
            for movement in [Travel::Reverse, Travel::Fast, Travel::Normal] {
                let mut u = Unit {
                    kind,
                    pos: start,
                    hp: 10.,
                    veterancy: card.veterancy,
                    orders: vec![movement.order_at(end)],
                    path: vec![end],
                    ..Default::default()
                };
                let reverse = movement == Travel::Reverse;
                let eta = travel_ticks(s.map(), start, end, card, movement).unwrap();
                assert_eq!(s.remaining_travel_ticks(&u), Some(eta));
                if reverse {
                    let speed = mover.field_mps() * mover.speed_factor(u.veterancy);
                    let seconds_per_mps = mover.acceleration(u.veterancy).recip()
                        + mover.braking(u.veterancy).recip();
                    let metres = distance(start, end);
                    let peak = (2. * metres / seconds_per_mps).sqrt().min(speed / 3.);
                    let duration = metres / peak + 0.5 * peak * seconds_per_mps;
                    let lateral = (duration / STEP).ceil() as u32;
                    assert!(
                        eta.abs_diff(lateral) <= 2,
                        "{} lateral ETA {eta}, expected {lateral}",
                        mover.id
                    );
                }
                check_arrival(s.map(), u.clone(), reverse, eta, 3);
                // A short leg can end before the hull finishes turning.
                u.path.insert(0, [-6002., 9993.]);
                let eta = s.remaining_travel_ticks(&u).unwrap();
                check_arrival(s.map(), u, reverse, eta, 3);
            }
        }
    }

    #[test]
    fn behemoth_eta_counts_driving_during_the_last_part_of_a_turn() {
        let s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        for movement in [Travel::Fast, Travel::Reverse] {
            let reverse = movement == Travel::Reverse;
            let goal = [-8000., 60.];
            let u = Unit {
                kind,
                pos: [-8000., 0.],
                hp: 10.,
                orders: vec![movement.order_at(goal)],
                path: vec![goal],
                ..Default::default()
            };
            let eta = s.remaining_travel_ticks(&u).unwrap();
            check_arrival(s.map(), u, reverse, eta, 5);
        }
    }

    #[test]
    fn truck_eta_counts_only_the_reverse_needed_for_a_clear_exit() {
        let s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "support_truck_heavy")
            .unwrap();
        for offset in [0., -5.] {
            let goal = [-2260., offset];
            let u = Unit {
                kind,
                pos: [-2200., offset],
                hp: 10.,
                orders: vec![Action::Fast(goal)],
                path: vec![goal],
                ..Default::default()
            };
            let eta = s.remaining_travel_ticks(&u).unwrap();
            check_arrival(s.map(), u, false, eta, HZ / 4);
        }
    }

    #[test]
    fn live_eta_includes_a_three_point_turn_in_a_tight_space() {
        let s = State::default();
        let goal = [-6000., 9945.];
        let u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_wheeled_apc_mk1")
                .unwrap(),
            pos: [-6000., 9995.],
            heading: PI / 2.,
            hp: 10.,
            orders: vec![Action::Fast(goal)],
            path: vec![goal],
            ..Default::default()
        };
        let eta = s.remaining_travel_ticks(&u).unwrap();
        check_arrival(s.map(), u, false, eta, HZ / 4);
    }

    #[test]
    fn plane_eta_requires_enough_fuel_to_return_from_its_destination() {
        let mut s = State {
            phase: Phase::Playing,
            ..Default::default()
        };
        let card = s.decks[1]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "vanguard_talon_strike")
            .unwrap();
        let mut d = Delivery {
            owner: 1,
            team: 1,
            gate: 1,
            movement: Travel::Normal,
            tick: 400 * HZ,
            card,
            pos: s.map().entries[0][1],
            ..Default::default()
        };
        // A fresh jet can reach the far gate. With less fuel remaining
        // the one-way trip still fits, but there is no fuel to return.
        let far_arrival = s.delivery_arrival_tick(&d).unwrap();
        s.tick = d.tick;
        s.deliveries.push(d.clone());
        s.deliver();
        let u = &s.units[0];
        assert_eq!(s.remaining_travel_ticks(u), Some(far_arrival - d.tick));
        s.tick += u.data().fuel_ticks() * 85 / 100 - (far_arrival - d.tick) * 3 / 4;
        assert!(far_arrival - d.tick < u.fuel_left(s.tick));
        assert_eq!(s.remaining_travel_ticks(u), None);

        // At the same fuel level the jet can still reach midfield.
        // Another 100 seconds on station makes even that trip too long.
        d.pos = [0., 0.];
        let arrival = s.delivery_arrival_tick(&d).unwrap();
        let mut u = u.clone();
        u.path = vec![d.pos];
        u.orders = vec![Action::Move(d.pos)];
        assert_eq!(s.remaining_travel_ticks(&u), Some(arrival - d.tick));
        s.tick += 100 * HZ;
        assert_eq!(s.remaining_travel_ticks(&u), None);

        // Even right by its own gate the jet must retain 15% of its tank.
        u.path = vec![[u.pos[0] - 1000., u.pos[1]]];
        u.orders = vec![Action::Move(u.path[0])];
        s.tick = u.born;
        let short = s.remaining_travel_ticks(&u).unwrap();
        s.tick = u.born + 255 * HZ - short;
        assert_eq!(s.remaining_travel_ticks(&u), None);
        s.tick -= 1;
        assert_eq!(s.remaining_travel_ticks(&u), Some(short));
    }

    #[test]
    fn live_estimate_uses_the_current_path_crew_and_speed_including_attack_marches() {
        let mut s = State {
            phase: Phase::Playing,
            ..Default::default()
        };
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_bastion_mbt")
            .unwrap();
        s.decks[0].cards[card].veterancy = 2;
        let dest = s.map().zones[5].pos;
        let d = Delivery {
            card,
            gate: 1,
            movement: Travel::Fast,
            pos: dest,
            ..Default::default()
        };
        let expected = s.delivery_arrival_tick(&d).unwrap();
        s.deliveries.push(d);
        s.deliver();
        let mut u = s.units[0].clone();
        assert_eq!(s.remaining_travel_ticks(&u), Some(expected));
        check_arrival(s.map(), u.clone(), false, expected, 2 * HZ);
        u.orders = vec![Action::Move(dest)];
        let normal = s.remaining_travel_ticks(&u).unwrap();
        check_arrival(s.map(), u.clone(), false, normal, 2 * HZ);
        u.orders = vec![Action::Reverse(dest)];
        let reverse = s.remaining_travel_ticks(&u).unwrap();
        check_arrival(s.map(), u.clone(), true, reverse, 2 * HZ);
        u.orders = vec![Action::Move(dest)];
        for _ in 0..HZ {
            u.move_tick(s.map(), false);
        }
        assert!(s.remaining_travel_ticks(&u).unwrap().abs_diff(normal - HZ) < 3);
        u.orders = vec![Action::Attack(17)];
        assert_eq!(s.remaining_travel_ticks(&u), None);
        u.orders = vec![Action::Fast(dest)];
        u.path.clear();
        assert_eq!(s.remaining_travel_ticks(&u), None);
    }

    #[test]
    fn gate_and_destination_times_use_the_passengers_actual_carrier_and_order() {
        let mut s = State::default();
        let card = &mut s.decks[0].cards[0];
        card.transport = Some(
            catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_transport_truck")
                .unwrap(),
        );
        card.veterancy = 3;
        let mut d = Delivery {
            gate: 1,
            tick: 17 * HZ,
            movement: Travel::Fast,
            pos: s.map().zones[5].pos,
            ..Default::default()
        };
        let arrival = s.delivery_arrival_tick(&d).unwrap();
        s.phase = Phase::Playing;
        s.tick = d.tick;
        s.deliveries.push(d.clone());
        s.deliver();
        let map = maps::get(s.map_id);
        check_arrival(map, s.units[0].clone(), false, arrival - d.tick, 2 * HZ);
        d.movement = Travel::Normal;
        let normal = s.delivery_arrival_tick(&d).unwrap() - d.tick;
        assert!(normal > arrival - d.tick);
        d.movement = Travel::Reverse;
        let reverse = s.delivery_arrival_tick(&d).unwrap() - d.tick;
        s.units.clear();
        s.deliveries.push(d.clone());
        s.deliver();
        check_arrival(map, s.units[0].clone(), true, reverse, 2 * HZ);
        d.pos = s.map().entries[0][d.gate];
        assert_eq!(s.delivery_arrival_tick(&d), Some(d.tick));
        d.gate = usize::MAX;
        assert_eq!(s.delivery_arrival_tick(&d), None);
    }

    #[test]
    fn carrier_and_passenger_enter_with_the_purchased_rank() {
        let mut state = State::default();
        let card = &mut state.decks[0].cards[0];
        assert!(card.transport.is_some());
        card.veterancy = 2;
        let mover = &catalog().units[card.transport.unwrap()];
        assert!(card.top_speed_mps() > mover.road_mps());
        state.deliveries.push(Delivery {
            pos: state.map().zones[0].pos,
            ..Default::default()
        });
        state.deliver();
        assert_eq!(state.units.len(), 2);
        assert!(state.units.iter().all(|u| u.veterancy == 2));
    }
}
