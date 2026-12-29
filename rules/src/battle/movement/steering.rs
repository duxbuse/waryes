//! Wheeled steering follows the tangent of a curve. The bearings passed to
//! the planner describe travel, so reversing leads with the rear of the hull.
use super::*;
use glam::Vec2;
use wheels::{Dynamics, Path, Segment};

#[derive(Clone, Debug, PartialEq)]
pub struct WheelRoute {
    goal: Point,
    finish: Option<f32>,
    reverse: bool,
    path: Path,
    index: usize,
    origin: Point,
    heading: f32,
    progress: f64,
    // A full three-point turn returns to the start. The driver can leave
    // the last reverse arc early if there is room to finish going forward.
    shunt: Option<(Point, bool)>,
    reverse_stop: Option<f32>,
    stop_for_shift: bool,
}

fn gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(2. * PI) - PI
}

pub(in crate::battle) fn facing_at(origin: Point, facing: Facing) -> Option<f32> {
    match facing {
        Facing::Heading(h) => Some(h),
        Facing::Towards(p) if p != origin => Some((Vec2::from(p) - Vec2::from(origin)).to_angle()),
        _ => None,
    }
}

fn rear(reverse: bool) -> f32 {
    if reverse { PI } else { 0. }
}

// Opposite steering locks in alternating gears make the middle chord
// cancel the two outer chords. The vehicle finishes at its starting point.
pub(in crate::battle) fn three_point_arcs(turn: f32, radius: f32) -> [Segment; 3] {
    let middle = 2. * (0.5 * (0.5 * turn).sin()).asin();
    let outer = 0.5 * (turn - middle);
    [outer, middle, outer].map(|turn| Segment {
        turn,
        length: radius * turn.abs(),
    })
}

impl WheelRoute {
    pub(in crate::battle) fn aim_origin(&self) -> Option<Point> {
        self.finish.map(|_| self.goal)
    }

    fn new(u: &Unit, goal: Point, finish: Option<f32>, reverse: bool) -> Self {
        Self {
            goal,
            finish,
            reverse,
            path: Path::default(),
            index: 0,
            origin: u.pos,
            heading: u.heading,
            progress: 0.,
            shunt: None,
            reverse_stop: None,
            stop_for_shift: false,
        }
    }

    // A short shunt may start by reversing for less than a metre. Brake
    // on the approach to the waypoint, before the first change of gear.
    fn check_next_leg(&mut self, u: &Unit, map: &maps::Map) {
        let Some(&next) = u.path.get(1) else {
            return;
        };
        let heading = self
            .path
            .segments
            .iter()
            .fold(self.heading, |h, s| h + s.turn);
        let bearing = heading + rear(self.reverse);
        self.stop_for_shift = wheels::plan(
            map,
            self.goal,
            bearing,
            next,
            None,
            u.data().min_turn_radius_m(),
        )
        .is_none();
    }

    fn three_point(&mut self, u: &Unit, map: &maps::Map, traffic: &Traffic, angle: f32) -> bool {
        let radius = u.data().min_turn_radius_m();
        for factor in [1., 0.5, 0.25, 0.125] {
            let turn = angle * factor;
            if turn.abs() * radius < 0.02 {
                break;
            }
            let segments = three_point_arcs(turn, radius);
            // Back up first on a narrow road. If the rear is blocked,
            // try the mirrored manoeuvre before reducing the turn.
            for backing in [true, false] {
                let mut pos = u.pos;
                let mut heading = u.heading;
                let open = segments.iter().enumerate().all(|(index, &s)| {
                    let start = pos;
                    let bearing = heading + rear(backing ^ (index == 1));
                    heading += s.turn;
                    let n = (s.length / 0.5).ceil().max(1.) as usize;
                    (1..=n).all(|i| {
                        let (next, _) = s.advance(start, bearing, s.length * (i as f32 / n as f32));
                        let clear = map.segment_open(pos, next) && traffic.clear_step(u, next);
                        pos = next;
                        clear
                    })
                });
                if open {
                    self.path = Path { segments };
                    self.shunt = Some((u.pos, backing));
                    return true;
                }
            }
        }
        false
    }

    fn backing(&self) -> bool {
        self.shunt
            .map_or(self.reverse, |(_, first)| first ^ (self.index == 1))
    }

    fn on_last_reverse(&self) -> bool {
        !self.reverse
            && self.shunt.is_some_and(|(start, backing)| {
                start != self.goal && self.index == if backing { 2 } else { 1 }
            })
    }

    // The earliest exit can skim a bank. Check its first arc at the
    // actual driving steps, including acceleration and road transitions.
    fn drive_out(
        &self,
        u: &Unit,
        map: &maps::Map,
        traffic: &Traffic,
        (pos, heading): (Point, f32),
        mut drive: Dynamics,
    ) -> Option<Self> {
        let to_goal = Vec2::from(self.goal) - Vec2::from(pos);
        if to_goal.dot(Vec2::from_angle(heading)) <= 0. {
            return None;
        }
        let data = u.data();
        let radius = data.min_turn_radius_m();
        let path = wheels::plan(map, pos, heading, self.goal, self.finish, radius)?;
        if path.segments.iter().any(|s| s.turn.abs() > PI) {
            return None;
        }
        let mut exit = Self::new(u, self.goal, self.finish, false);
        exit.origin = pos;
        exit.heading = heading;
        exit.path = path;
        exit.skip_empty();
        if exit.index == 3 {
            return None;
        }
        let mut preview = exit.clone();
        let mut previous = pos;
        while preview.index == exit.index && path.segments[exit.index].turn != 0. {
            let pace = if map.paved(previous) {
                data.road_mps()
            } else {
                data.field_mps()
            };
            drive.cruise = pace * STEP * data.speed_factor(u.veterancy) / STEP;
            let (point, _, _, speed) = preview.advance(drive);
            if !map.segment_open(previous, point) || !traffic.clear_segment(u, previous, point) {
                return None;
            }
            previous = point;
            drive.start = speed;
        }
        Some(exit)
    }

    // Find the clearance point in advance so the final reverse can brake
    // to a stop there. Recheck at the actual pose for changing traffic.
    fn prepare_shift(&mut self, clear: impl Fn(Point, f32, bool) -> bool) {
        let Some((start, backing)) = self.shunt else {
            return;
        };
        if self.reverse || start == self.goal {
            return;
        }
        let segment = self.path.segments[self.index];
        let last = if backing { 2 } else { 1 };
        if self.index + 1 == last && self.progress == 0. {
            let (p, h) = segment.advance(self.origin, self.heading, segment.length);
            if clear(p, h, true) {
                self.reverse_stop = Some(0.);
            }
        }
        if self.index != last
            || self
                .reverse_stop
                .is_some_and(|end| end > self.progress as f32)
        {
            return;
        }
        let mut lo = self.progress as f32;
        let mut hi = segment.length;
        while hi - lo > 0.0001 {
            let mid = (lo + hi) * 0.5;
            let (p, _) = segment.advance(self.origin, self.heading + PI, mid);
            let h = self.heading + segment.turn * (mid / segment.length);
            if clear(p, h, false) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        self.reverse_stop = Some(hi);
    }

    // Measure progress from the start of each segment. Integrating short
    // steps into world coordinates would lose metres on long road trips.
    fn advance(&mut self, mut drive: Dynamics) -> (Point, f32, bool, f32) {
        let backing = self.backing();
        if backing {
            drive.cruise *= 0.5;
        }
        let segment = self.path.segments[self.index];
        let cap = drive.cap(segment);
        let end_speed = if self.shunt.is_none() {
            drive.exit_speed(self.path, self.index)
        } else if self.reverse_stop == Some(0.) && !backing {
            // The forward arc runs directly into the exit.
            cap
        } else {
            0.
        };
        let end = if self.on_last_reverse() {
            self.reverse_stop.unwrap_or(segment.length)
        } else {
            segment.length
        };
        let remaining = (f64::from(end) - self.progress).max(0.) as f32;
        let (mut travel, mut speed) = drive_step(
            drive.start,
            cap,
            drive.acceleration,
            drive.braking,
            remaining,
            end_speed,
        );
        if segment.turn != 0. {
            // A newly blocked route can force a sharper turn than planned.
            travel = travel.min(drive.corner * STEP);
            speed = speed.min(drive.corner);
        }
        self.progress = if travel >= remaining {
            f64::from(end)
        } else {
            self.progress + f64::from(travel)
        };
        let distance = self.progress as f32;
        let bearing = self.heading + rear(backing);
        let (point, _) = segment.advance(self.origin, bearing, distance);
        let mut heading = self.heading + segment.turn * (distance / segment.length).min(1.);
        if point == self.goal
            && self.shunt.is_none()
            && segment.length - distance < 0.001
            && self.path.segments[self.index + 1..]
                .iter()
                .all(|s| s.length < 1e-5)
        {
            // Finish the tiny residual turn on the last representable
            // displacement. A stationary hull cannot correct its yaw.
            heading = self.heading + segment.turn;
        }
        // A sub-millimetre remainder can round away at large map coordinates.
        // If we are already at the join, start the next leg on the next tick.
        if distance >= segment.length
            || (end_speed > 0.
                && distance + travel >= segment.length
                && point == segment.advance(self.origin, bearing, segment.length).0)
        {
            speed = speed.min(end_speed);
            heading = self.heading + segment.turn;
            self.index += 1;
            self.origin = point;
            self.heading += segment.turn;
            self.progress = 0.;
            self.skip_empty();
            if self.index == 3 {
                return (self.shunt.map_or(self.goal, |s| s.0), heading, true, speed);
            }
        }
        (point, heading, false, speed)
    }

    fn skip_empty(&mut self) {
        while self.index < 3 && self.path.segments[self.index].length < 1e-5 {
            self.index += 1;
        }
    }
}

impl Unit {
    pub(super) fn arrival_heading(&self, goal: Point) -> Option<f32> {
        if self.path.len() != 1 {
            return None;
        }
        match self.orders.as_slice() {
            [Face(facing), ..] | [Move(_) | Fast(_) | Reverse(_), Face(facing), ..] => {
                facing_at(goal, *facing)
            }
            _ => None,
        }
    }

    fn arrive(&mut self, exit_speed: f32) {
        self.wheel_route = None;
        self.path.remove(0);
        self.drive_speed = self.drive_speed.min(exit_speed);
    }

    fn wheel_plan(
        &self,
        map: &maps::Map,
        traffic: &Traffic,
        goal: Point,
        finish: Option<f32>,
        reverse: bool,
        drive: Dynamics,
    ) -> Option<WheelRoute> {
        let mut route = WheelRoute::new(self, goal, finish, reverse);
        let radius = self.data().min_turn_radius_m();
        let bearing = self.heading + rear(reverse);
        let turn = if goal == self.pos {
            gap(self.heading, finish?)
        } else {
            gap(
                bearing,
                (Vec2::from(goal) - Vec2::from(self.pos)).to_angle(),
            )
        };
        let path = finish.and_then(|h| {
            let mut motion = drive;
            if reverse {
                motion.cruise *= 0.5;
            }
            wheels::fastest(
                map,
                self.pos,
                bearing,
                goal,
                h + rear(reverse),
                radius,
                motion,
            )
        });
        if let Some(path) = path.or_else(|| {
            // A tight destination may require a separate facing manoeuvre.
            (self.pos != goal)
                .then(|| wheels::plan(map, self.pos, bearing, goal, None, radius))
                .flatten()
        }) {
            route.path = path;
            route.check_next_leg(self, map);
        } else if !route.three_point(self, map, traffic, turn) {
            return None;
        }
        route.skip_empty();
        (route.index < 3).then_some(route)
    }

    pub(in crate::battle) fn drive_to_aim(
        &mut self,
        map: &maps::Map,
        traffic: &Traffic,
        anchor: Point,
        aim: Point,
    ) {
        let data = self.data();
        let speed = if map.paved(self.pos) {
            data.road_mps()
        } else {
            data.field_mps()
        };
        let finish = facing_at(anchor, Facing::Towards(aim));
        self.drive_wheels(
            map,
            traffic,
            anchor,
            false,
            speed * data.speed_factor(self.veterancy) * STEP,
            finish,
        );
    }

    pub(super) fn drive_wheels(
        &mut self,
        map: &maps::Map,
        traffic: &Traffic,
        goal: Point,
        reverse: bool,
        pace: f32,
        finish: Option<f32>,
    ) {
        let data = self.data();
        let radius = data.min_turn_radius_m();
        let limit = data.turn_rate(self.veterancy) * STEP;
        let bearing = self.heading + rear(reverse);
        let corner = radius * data.turn_rate(self.veterancy);
        let mut drive = Dynamics::wheeled(
            data,
            self.veterancy,
            self.drive_speed,
            pace / STEP,
            goal,
            self.path.get(1).copied(),
        );
        let cruise = drive.cruise * if reverse { 0.5 } else { 1. };
        drive.end = drive.end.max(self.through_speed(goal, cruise));
        if self.pos == goal && finish.is_none_or(|h| gap(self.heading, h).abs() < 1e-5) {
            self.arrive(drive.end);
            return;
        }
        if self
            .wheel_route
            .as_ref()
            .is_none_or(|r| r.goal != goal || r.reverse != reverse || r.finish != finish)
        {
            self.wheel_route = self
                .wheel_plan(map, traffic, goal, finish, reverse, drive)
                .map(Box::new);
        }
        let Some(current) = self.wheel_route.as_deref() else {
            self.drive_speed = 0.;
            return;
        };
        let mut route = current.clone();
        // Check before every reversing step, including the first. Rebase
        // the exit at the actual pose so the heading remains continuous.
        if route.on_last_reverse()
            && let Some(exit) = route.drive_out(self, map, traffic, (self.pos, self.heading), drive)
        {
            if route.progress > 0. && drive.start > 0. {
                // An ally moved out of the way during the reverse. Brake
                // now and check the exit again at the actual stopping point.
                let stop = route.progress as f32 + drive.start.powi(2) / (2. * drive.braking);
                route.reverse_stop = route.reverse_stop.map(|planned| planned.min(stop));
            } else {
                // A parked vehicle farther along the straight may still need
                // a passing tangent. The traffic check below handles that step.
                route = exit;
                route.check_next_leg(self, map);
            }
        }
        if route.stop_for_shift {
            drive.end = 0.;
        }
        if route.shunt.is_some() {
            route.prepare_shift(|point, heading, rolling| {
                let start = if rolling {
                    drive.corner.min(drive.cruise)
                } else {
                    0.
                };
                current
                    .drive_out(
                        self,
                        map,
                        traffic,
                        (point, heading),
                        Dynamics { start, ..drive },
                    )
                    .is_some()
            });
        }
        let mut backing = route.backing();
        let (mut point, mut heading, mut arrived, mut speed) = route.advance(drive);
        let mut keep = true;
        // A traffic suggestion is a desired tangent, never a lateral step.
        match traffic.steer(self, map, goal, point) {
            traffic::Step::Arrived if route.shunt.is_none() => {
                self.arrive(0.);
                return;
            }
            traffic::Step::Wait if route.shunt.is_none() => {
                self.drive_speed = 0.;
                return;
            }
            traffic::Step::Pass { axis, .. } if route.shunt.is_none() => {
                let angle = gap(bearing, axis.to_angle());
                let steer = |back: bool| {
                    let cap = drive.cruise * if reverse ^ back { 0.5 } else { 1. };
                    let (length, speed) = drive_step(
                        drive.start,
                        cap.min(corner),
                        drive.acceleration,
                        drive.braking,
                        distance(self.pos, goal),
                        0.,
                    );
                    let length = length.min(radius * limit);
                    let turn = angle.clamp(-length / radius, length / radius);
                    let arc = Segment { turn, length };
                    let (p, _) = arc.advance(self.pos, bearing + rear(back), length);
                    (traffic.clear_step(self, p) && map.segment_open(self.pos, p)).then_some((
                        p,
                        self.heading + turn,
                        speed.min(corner),
                        reverse ^ back,
                    ))
                };
                // Nose-to-nose or just after unloading, the tangent can
                // require more room than is left. Back out on opposite lock.
                let Some(step) = steer(false).or_else(|| steer(true)) else {
                    self.drive_speed = 0.;
                    return;
                };
                (point, heading, speed, backing) = step;
                keep = false;
                arrived = false;
            }
            _ if route.shunt.is_some() && !traffic.clear_step(self, point) => {
                self.drive_speed = 0.;
                return;
            }
            _ => {}
        }
        if !map.segment_open(self.pos, point) {
            self.wheel_route = None;
            self.drive_speed = 0.;
            return;
        }
        self.drive_speed = speed;
        self.drive_bearing = heading + rear(backing);
        if point != self.pos {
            self.turn_hull(self.heading, heading - self.heading);
            self.after_move();
            self.pos = point;
        }
        if route.shunt.is_none() && (arrived || point == goal && finish.is_none()) {
            self.arrive(drive.end);
        } else if arrived || !keep {
            self.wheel_route = None;
        } else {
            *self.wheel_route.as_deref_mut().unwrap() = route;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vehicle(id: &str, pos: Point, goal: Point) -> Unit {
        Unit {
            kind: catalog().units.iter().position(|u| u.id == id).unwrap(),
            pos,
            orders: vec![Fast(goal)],
            path: vec![goal],
            ..Default::default()
        }
    }

    #[test]
    fn a_wheeled_vehicle_accelerates_and_brakes_even_at_the_map_edge() {
        let map = maps::get(0);
        let goal = [-5960., 9995.];
        let mut truck = vehicle("sdf_transport_truck", [-6000., 9995.], goal);
        let mut steps = Vec::new();
        for _ in 0..20 * HZ {
            let old = truck.pos;
            truck.move_tick(map, false);
            steps.push(distance(old, truck.pos));
            if truck.path.is_empty() {
                break;
            }
        }
        assert_eq!(truck.pos, goal);
        assert!(truck.path.is_empty());
        let peak = steps.iter().copied().fold(0., f32::max);
        assert!(steps[0] < peak * 0.1);
        assert!(*steps.last().unwrap() < peak * 0.1);
    }

    #[test]
    fn a_vehicle_brakes_before_a_waypoint_that_requires_backing_up() {
        let map = maps::get(0);
        let turn = [-2200., 0.];
        let goal = [-2260., 0.];
        let mut truck = vehicle("sdf_armored_transport", [-2240., 0.], goal);
        truck.path.insert(0, turn);
        for _ in 0..12 * HZ {
            let speed = truck.drive_speed;
            truck.move_tick(map, false);
            assert!(speed - truck.drive_speed <= truck.data().braking_mps2 * STEP + 0.001);
            if truck.path.len() == 1 {
                break;
            }
        }
        assert_eq!(truck.pos, turn);
        assert_eq!(truck.drive_speed, 0.);
        truck.move_tick(map, false);
        assert!(truck.pos[0] < turn[0]);
    }

    #[test]
    fn straight_waypoints_keep_cruising_until_the_last_stop() {
        let map = maps::get(0);
        let bend = [-5960., 9995.];
        let stop = [-5920., 9995.];
        for queued in [false, true] {
            let mut truck = vehicle("sdf_transport_truck", [-6000., 9995.], bend);
            if queued {
                truck.orders.push(Fast(stop));
            } else {
                truck.path.push(stop);
            }
            let cruise = truck.data().field_mps();
            for _ in 0..15 * HZ {
                truck.move_tick(map, false);
                if truck.pos == bend {
                    break;
                }
            }
            assert_eq!(truck.pos, bend);
            assert!(
                (truck.drive_speed - cruise).abs() < 0.01,
                "queued {queued}, actual {} expected {cruise}, paved {}",
                truck.drive_speed,
                map.paved(bend)
            );
        }
    }

    #[test]
    fn wheeled_turns_slow_before_the_curve_and_stop_on_the_requested_bearing() {
        let map = maps::get(0);
        let goal = [-5900., 9930.];
        let mut u = vehicle("sdf_wheeled_apc_mk1", [-6000., 9940.], goal);
        u.orders.push(Face(Facing::Heading(-PI / 2.)));
        let mut peak = 0_f32;
        let corner = u.data().min_turn_radius_m() * u.data().turn_rate(0);
        for _ in 0..20 * HZ {
            let old = u.drive_speed;
            u.move_tick(map, false);
            assert!(u.drive_speed - old <= u.data().acceleration_mps2 * STEP + 0.001);
            assert!(
                old - u.drive_speed <= u.data().braking_mps2 * STEP + 0.001,
                "at {:?}, {old} -> {}",
                u.pos,
                u.drive_speed
            );
            if let Some(route) = u.wheel_route.as_ref()
                && route.path.segments[route.index].turn != 0.
            {
                assert!(u.drive_speed <= corner + 0.001);
            }
            peak = peak.max(u.drive_speed);
            if u.path.is_empty() {
                break;
            }
        }
        assert!(peak > corner);
        assert_eq!(u.pos, goal);
        assert!(gap(u.heading, -PI / 2.).abs() < 1e-5, "yaw {}", u.heading);
        assert_eq!(u.drive_speed, 0.);
    }

    #[test]
    fn a_clearing_lane_cannot_instantly_reverse_the_trucks_momentum() {
        let map = maps::get(0);
        let goal = [-2260., 0.];
        let mut u = vehicle("support_truck_heavy", [-2200., 0.], goal);
        let mut blocker = vehicle("sdf_transport_truck", [-2220., -13.9], goal);
        blocker.id = 2;
        blocker.hp = 1.;
        blocker.orders.clear();
        blocker.path.clear();
        u.id = 1;
        u.hp = 1.;
        let mut cleared = false;
        for _ in 0..20 * HZ {
            if u.wheel_route
                .as_ref()
                .is_some_and(|route| route.on_last_reverse() && route.progress > 0.5)
            {
                cleared = true;
            }
            let traffic = if cleared {
                Traffic::default()
            } else {
                Traffic::new(&[u.clone(), blocker.clone()], &[])
            };
            let before = u.drive_speed;
            let direction = u.drive_bearing;
            u.drive(map, false, &traffic);
            if (direction - u.drive_bearing).cos() < 0. {
                assert!(before < 0.01, "gear change at {before} m/s");
            }
            if u.path.is_empty() {
                break;
            }
        }
        assert!(cleared);
        assert_eq!(u.pos, goal);
    }

    #[test]
    fn reverse_changes_gear_at_rest_and_continues_when_the_exit_is_clear() {
        for offset in [0., -5.] {
            let goal = [-2260., offset];
            let mut u = vehicle("support_truck_heavy", [-2200., offset], goal);
            let mut gear = true;
            for _ in 0..20 * HZ {
                let old = u.drive_speed;
                u.move_tick(maps::get(0), false);
                let backing = (u.drive_bearing - u.heading).cos() < 0.;
                if gear != backing {
                    assert!(old < 0.01, "gear change at {old} m/s, offset {offset}");
                }
                gear = backing;
                if u.path.is_empty() {
                    break;
                }
            }
            assert_eq!(u.pos, goal);
            assert_eq!(u.drive_speed, 0.);
        }
    }
}
