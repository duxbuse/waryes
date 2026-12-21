//! Local passing and clearance for allied ground traffic.

use super::*;
use glam::Vec2;

// Hull widths in metres. The clearance belongs to gameplay, independent
// of the camera zoom, selection circles or cosmetic barrel extensions.
fn radius(u: &Unit) -> f32 {
    if u.on_foot() {
        2.1
    } else {
        match u.data().category.as_str() {
            "TNK" | "ART" => 5.,
            "AA" => 4.5,
            _ => 4.,
        }
    }
}

impl State {
    /// A filtered snapshot drops finished orders. Check the last hop against
    /// the same allied clearance rules that can consume an occupied waypoint.
    pub fn completed_occupied_waypoint(&self, u: &Unit, action: Action) -> bool {
        let Some(goal) = action.waypoint() else {
            return false;
        };
        if !u.present() || u.airborne() || u.building.is_some() || distance(u.pos, goal) > LOOK {
            return false;
        }
        let mut actor = u.clone();
        actor.orders = vec![action];
        actor.path = vec![goal];
        let pos = Vec2::from(actor.pos);
        let step = pos.move_towards(goal.into(), pace(&actor) * STEP);
        matches!(
            Traffic::new(&self.units).steer(&actor, self.map(), goal, step.into()),
            Step::Arrived
        )
    }
}

pub(super) enum Step {
    Direct,
    Pass(Point),
    Wait,
    Arrived,
}

struct Body {
    start: Vec2,
    end: Vec2,
    id: u32,
    team: usize,
    radius: f32,
    boarding: Option<u32>,
    travel: Vec2,
}

fn pace(u: &Unit) -> f32 {
    let data = u.data();
    data.road_mps()
        * (1. + 0.2 * data.veterancy_bonus * u.veterancy as f32)
        * if matches!(u.orders.first(), Some(Reverse(_))) {
            0.5
        } else {
            1.
        }
}

fn boarding(u: &Unit) -> Option<u32> {
    match u.orders.first() {
        Some(Mount(id)) => Some(*id),
        _ => None,
    }
}

#[derive(Default)]
pub(in crate::battle) struct Traffic {
    bodies: Vec<Body>,
    by_x: Vec<usize>,
}

const LOOK: f32 = 40.;
const PASS_MARGIN: f32 = 0.65;

impl State {
    // Each passenger is placed immediately, so the next one sees its reservation.
    // Use live positions, including allies who have already moved this tick.
    pub(super) fn clear_exit(
        &self,
        squad: &Unit,
        origin: Point,
        bearing: f32,
        offset: f32,
        site: Option<Site>,
    ) -> Option<Point> {
        let map = self.map();
        let r = radius(squad);
        let clear = |p| {
            !site.is_some_and(|s| s.defensive && s.contains(p))
                && map.walkable(p)
                && self.units.iter().all(|u| {
                    // Don't let an unseen enemy influence the exit chosen.
                    if u.team != squad.team || !u.present() || u.building.is_some() || u.airborne()
                    {
                        return true;
                    }
                    // Units exiting during a tick join the traffic index next tick.
                    let stride = if u.path.is_empty() {
                        0.
                    } else {
                        pace(u) * STEP
                    };
                    distance(u.pos, p) >= r + radius(u) + stride + 0.05
                })
        };
        if offset == 0. && clear(origin) {
            return Some(origin);
        }
        let spacing = 2. * r + 0.25;
        let start = Vec2::from(origin);
        (0..6)
            .flat_map(|ring| {
                let d = offset.max(spacing) + ring as f32 * spacing;
                (0..24).map(move |turn| {
                    let angle = bearing + turn as f32 * PI / 12.;
                    (start + Vec2::from_angle(angle) * d).into()
                })
            })
            .find(|&p| clear(p) && map.segment_open(origin, p))
    }

    pub(super) fn dismount_position(
        &self,
        i: usize,
        squad: &Unit,
        origin: Point,
        rng: &mut u32,
    ) -> Option<Point> {
        let bearing = draw(rng) * 2. * PI;
        let separation = radius(&self.units[i]) + radius(squad) + 0.15 + draw(rng) * 0.5;
        self.clear_exit(squad, origin, bearing, separation, None)
    }
}

impl Traffic {
    pub(in crate::battle) fn new(units: &[Unit]) -> Self {
        if units.len() < 2 {
            return Self::default();
        }
        let mut bodies = Vec::with_capacity(units.len());
        let mut by_x = Vec::with_capacity(units.len());
        for (i, u) in units.iter().enumerate() {
            let grounded = u.present() && !u.airborne() && u.building.is_none();
            if grounded {
                by_x.push(i);
            }
            bodies.push(Body {
                start: u.pos.into(),
                end: u.pos.into(),
                id: u.id,
                team: u.team,
                radius: if grounded { radius(u) } else { 0. },
                boarding: boarding(u),
                travel: u.path.first().map_or(Vec2::ZERO, |&p| {
                    (Vec2::from(p) - Vec2::from(u.pos)).normalize_or_zero() * pace(u)
                }),
            });
        }
        // Stable ties even if an unobserved opponent is added or removed.
        by_x.sort_unstable_by(|&a, &b| {
            bodies[a]
                .start
                .x
                .total_cmp(&bodies[b].start.x)
                .then(a.cmp(&b))
        });
        Self { bodies, by_x }
    }

    pub(super) fn finish(&mut self, i: usize, u: &Unit) {
        if let Some(body) = self.bodies.get_mut(i) {
            body.end = u.pos.into();
            if !u.present() || u.building.is_some() || u.airborne() {
                body.radius = 0.;
            }
        }
    }

    // A parked ally can cover the exact gate or entrance. Complete the
    // interaction from the edge of that hull, only on unobstructed ground.
    pub(super) fn at_entrance(&self, u: &Unit, goal: Point, map: &maps::Map) -> bool {
        let pos = Vec2::from(u.pos);
        let door = Vec2::from(goal);
        if u.path.len() > 1 || pos.distance_squared(door) > 12. * 12. {
            return false;
        }
        self.bodies.iter().any(|b| {
            let gap = radius(u) + b.radius;
            b.team == u.team
                && b.id != u.id
                && b.radius > 0.
                && b.travel == Vec2::ZERO
                && b.start.distance_squared(door) < gap * gap
                && b.start.distance_squared(pos) <= (gap + pace(u) * STEP + 0.1).powi(2)
                && pos.distance_squared(door) <= (gap + 2.).powi(2)
        }) && map.segment_open(u.pos, goal)
    }

    pub(super) fn steer(&self, u: &Unit, map: &maps::Map, goal: Point, step: Point) -> Step {
        let pos = Vec2::from(u.pos);
        if matches!(u.orders.first(), Some(Garrison(_)))
            && u.path.len() == 1
            && distance(u.pos, goal) <= 3.
        {
            // Occupants share the last metre through the same doorway.
            return Step::Direct;
        }
        let lo = self
            .by_x
            .partition_point(|&i| self.bodies[i].start.x < pos.x - LOOK);
        let hi = self
            .by_x
            .partition_point(|&i| self.bodies[i].start.x <= pos.x + LOOK);
        if hi - lo < 2 {
            return Step::Direct;
        }
        let target = boarding(u);
        let nearby = self.by_x[lo..hi]
            .iter()
            .map(|&i| &self.bodies[i])
            .filter(|b| {
                b.id != u.id
                    && b.team == u.team
                    && b.radius > 0.
                    && b.start.distance_squared(pos) < LOOK * LOOK
                    && target != Some(b.id)
                    && b.boarding != Some(u.id)
            });
        let mut neighbors = nearby.peekable();
        if neighbors.peek().is_none() {
            return Step::Direct;
        }
        let r = radius(u);
        let goal = Vec2::from(goal);
        let forward = (goal - pos).normalize_or_zero();
        let speed = pace(u);
        let motion = Vec2::from(step) - pos;
        let stride = motion.length();
        let mut blocker = None;
        let mut closest = LOOK * LOOK;
        let mut direct = true;
        let mut covered = false;
        let mut at_edge = false;
        for other in neighbors.clone() {
            let gap = r + other.radius;
            let offset = other.start - pos;
            let d2 = offset.length_squared();
            let ahead = forward.dot(offset);
            let near_goal = goal.distance_squared(other.start) < gap * gap;
            // Two vehicles can share a road join that is closer than a
            // hull width. Skip only an intermediate navigation point,
            // never a player's queued destination or a turn around terrain.
            let near_body = d2 <= (gap + stride + 0.1).powi(2);
            if near_goal
                && u.path.len() > 1
                && (near_body || goal.distance_squared(pos) < (gap * 3.).powi(2))
                && map.segment_open(u.pos, u.path[1])
            {
                return Step::Arrived;
            }
            let occupied =
                u.path.len() == 1 && (other.travel == Vec2::ZERO || other.end == goal) && near_goal;
            if occupied && u.orders.first().and_then(|a| a.waypoint()).is_some() {
                if near_body {
                    return Step::Arrived;
                }
                covered |= goal.distance_squared(pos) < (2. * gap + stride + 2.).powi(2);
            }
            // Slow vehicles can travel less than the steering margin per tick.
            at_edge |= d2 <= (gap + stride + PASS_MARGIN).powi(2)
                && ahead > 0.
                && other.travel == Vec2::ZERO;
            let blocked = !clear(pos, motion, other, gap);
            direct &= !blocked;
            if d2 < closest
                && (blocked
                    || d2 < 0.01
                    || !occupied
                        && ahead > 0.
                        && ahead < (goal - pos).length().min(gap * 3.5)
                        && forward.perp_dot(offset).abs() < gap + 0.5
                        && other.travel.dot(forward) + 0.01 < speed)
            {
                closest = d2;
                blocker = Some(other);
            }
        }
        // A ring of parked allies can prevent reaching the vehicle covering
        // a waypoint. Let the queue continue from the near edge of the group.
        if covered && at_edge && map.segment_open(u.pos, goal.into()) {
            return Step::Arrived;
        }
        let Some(other) = blocker else {
            return Step::Direct;
        };
        // Tangents to the closest occupied disc give a short passing arc.
        // For a head-on tie both drivers keep to their own right.
        let offset = other.start - pos;
        let direction = offset.try_normalize().unwrap_or(forward);
        let sin = ((r + other.radius + PASS_MARGIN) / closest.sqrt()).min(1.);
        // On a bend two nearly head-on vehicles may both sidestep in
        // the same world direction. Treat small offsets as a tie once
        // they need a full side step to clear one another.
        let lateral = forward.perp_dot(offset);
        let tied = lateral.abs() < 0.25 && other.travel.dot(forward) < 0. && sin == 1.;
        let side = if closest < 0.01 {
            if u.id < other.id { 1. } else { -1. }
        } else if !tied && lateral > 0. {
            -1.
        } else {
            1.
        };
        let cos = (1. - sin * sin).sqrt();
        let tangent = direction.perp() * side;
        let can_take = |axis: Vec2| {
            let q = pos + axis * stride;
            (neighbors
                .clone()
                .all(|b| clear(pos, q - pos, b, r + b.radius))
                && map.segment_open(u.pos, q.into()))
            .then_some(Step::Pass(q.into()))
        };
        // Look for a way out of a pocket only when the hulls are too
        // close to pass between. Including other rows can cause the
        // driver to alternate sides on every tick.
        if other.travel == Vec2::ZERO
            && neighbors.clone().any(|b| {
                b.id != other.id
                    && b.travel == Vec2::ZERO
                    && b.start.distance_squared(other.start)
                        < (other.radius + b.radius + 2. * r).powi(2)
            })
        {
            let reach = (goal - pos).length().min(20.);
            for turn in 1..12 {
                let axis = Vec2::from_angle(turn as f32 * PI / 12.);
                for sign in [1., -1.] {
                    let axis = forward.rotate(Vec2::new(axis.x, axis.y * sign));
                    if neighbors.clone().all(|b| {
                        b.travel != Vec2::ZERO || clear(pos, axis * reach, b, r + b.radius + 0.2)
                    }) && let Some(step) = can_take(axis)
                    {
                        return step;
                    }
                }
            }
        }
        // Purchases and dismounts can start within an ally's clearance.
        // Peel away instead of pinning a squad behind its own transport.
        if closest < (r + other.radius).powi(2) {
            for axis in [
                forward + tangent * 0.5,
                tangent - direction * 0.35,
                -tangent - direction * 0.35,
                -direction,
            ] {
                if let Some(step) = can_take(axis.normalize_or_zero()) {
                    return step;
                }
            }
        }
        for axis in [
            direction * cos + tangent * sin,
            direction * cos - tangent * sin,
            tangent,
            -tangent,
        ] {
            if axis.dot(forward) < -0.1 {
                continue;
            }
            if let Some(step) = can_take(axis) {
                return step;
            }
        }
        if direct {
            return Step::Direct;
        }
        // A second vehicle can close both tangents. Probe a bounded fan,
        // including a rear quarter, to let opposing traffic clear the jam.
        let side_axis = forward.perp() * side;
        for (ahead, across) in [
            (0.8660254, 0.5),
            (0.5, 0.8660254),
            (0., 1.),
            (-0.5, 0.8660254),
            (-0.8660254, 0.5),
        ] {
            for sign in [1., -1.] {
                if let Some(step) = can_take(forward * ahead + side_axis * (sign * across)) {
                    return step;
                }
            }
        }
        Step::Wait
    }
}

// Sweep relative displacements. Earlier units have already reserved their
// step, later units must leave room for that step when their turn comes.
fn clear(pos: Vec2, motion: Vec2, b: &Body, gap: f32) -> bool {
    let offset = b.start - pos;
    let relative = motion - (b.end - b.start);
    let t = (offset.dot(relative) / relative.length_squared().max(1e-9)).clamp(0., 1.);
    (offset - relative * t).length_squared() >= (gap * gap).min(offset.length_squared())
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn road(map: usize) -> State {
        let mut s = State::default();
        assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
        for owner in 0..=1 {
            assert!(s.apply(owner, Order::Ready));
        }
        s
    }

    fn add(s: &mut State, name: &str, pos: Point) -> u32 {
        let kind = catalog().units.iter().position(|k| k.id == name).unwrap();
        let id = s.next_id;
        s.next_id += 1;
        s.units.push(Unit {
            kind,
            pos,
            id,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..Default::default()
        });
        id
    }

    fn check_clear_ground(s: &State) {
        for (i, u) in s.units.iter().enumerate() {
            assert!(u.present() && u.building.is_none() && s.map().walkable(u.pos));
            for v in &s.units[..i] {
                assert!(
                    distance(u.pos, v.pos) >= super::radius(u) + super::radius(v),
                    "overlap between {} at {:?} and {} at {:?}",
                    u.id,
                    u.pos,
                    v.id,
                    v.pos,
                );
            }
        }
    }

    #[test]
    fn dismounts_reserve_space_around_a_parked_convoy() {
        let mut s = road(0);
        let mut carriers = vec![];
        for x in [-5010., -5000., -4990.] {
            let id = add(&mut s, "sdf_transport_truck", [x, 0.]);
            carriers.push(id);
            add(&mut s, "sdf_trooper", [x, 0.]);
            s.units.last_mut().unwrap().mounted = Some(id);
        }
        assert!(s.command(0, &carriers, Unload, false));
        check_clear_ground(&s);
        for pair in s.units.as_chunks::<2>().0 {
            assert!(s.map().segment_open(pair[0].pos, pair[1].pos));
            assert!(distance(pair[0].pos, pair[1].pos) < 12.);
        }
    }

    #[test]
    fn simultaneous_exits_clear_the_door_and_each_other() {
        let mut s = road(0);
        let site = s.building(0).unwrap();
        let door = site.exit(s.map()).unwrap();
        add(&mut s, "sdf_bastion_mbt", door);
        let squads = [0, 1].map(|_| {
            let id = add(&mut s, "sdf_trooper", site.pos);
            s.units.last_mut().unwrap().building = Some(0);
            id
        });
        assert!(s.command(0, &squads, Ungarrison, false));
        for _ in 0..2 * HZ {
            s.step();
        }
        check_clear_ground(&s);
        for u in &s.units[1..] {
            assert!(s.map().segment_open(door, u.pos));
            assert!(distance(door, u.pos) < 15.);
        }
    }

    #[test]
    fn convoy_overtakes_and_keeps_assigned_formation_slots() {
        let mut s = road(0);
        let slots = vec![
            (add(&mut s, "sdf_bastion_mbt", [-5000., 0.]), [-4680., 0.]),
            (
                add(&mut s, "vanguard_scout_skimmer", [-5040., 0.]),
                [-4620., 0.],
            ),
            (
                add(&mut s, "sdf_transport_truck", [-5060., 0.]),
                [-4650., 0.],
            ),
        ];
        assert!(s.apply(
            0,
            Order::Formation {
                movement: Travel::Normal,
                slots: slots.clone(),
            }
        ));
        let mut passed = false;
        for _ in 0..20 * HZ {
            let prev = [0, 1, 2].map(|i| s.units[i].pos);
            s.step();
            for (i, u) in s.units.iter().enumerate() {
                for (j, v) in s.units[..i].iter().enumerate() {
                    assert!(
                        swept(prev[i], prev[j], u.pos, v.pos)
                            >= super::radius(u) + super::radius(v)
                    );
                }
            }
            passed |= s.units[1].pos[0] > s.units[0].pos[0] && !s.units[0].orders.is_empty();
            if s.units.iter().all(|u| u.orders.is_empty()) {
                break;
            }
        }
        assert!(passed);
        for (id, pos) in slots {
            assert_eq!(s.units[s.index(id).unwrap()].pos, pos);
        }
    }

    #[test]
    fn faster_vehicle_passes_a_moving_ally_then_returns_to_its_route() {
        let mut s = road(0);
        let runner = add(&mut s, "vanguard_scout_skimmer", [-5000., 0.]);
        let lead = add(&mut s, "sdf_bastion_mbt", [-4950., 0.]);
        let end = [-4700., 0.];
        assert!(s.command(0, &[runner], Move(end), false));
        assert!(s.command(0, &[lead], Move([-4600., 0.]), false));
        let mut clearance = f32::INFINITY;
        let mut lateral = 0_f32;
        for _ in 0..10 * HZ {
            let (a, b) = (s.units[0].pos, s.units[1].pos);
            s.step();
            let p = s.units[0].pos;
            clearance = clearance.min(swept(a, b, p, s.units[1].pos));
            lateral = lateral.max(p[1].abs());
            if s.units[0].orders.is_empty() {
                break;
            }
        }
        eprintln!(
            "Overtake after {} ticks, minimum gap {clearance:.2} m, peak lateral offset {lateral:.2} m",
            s.tick
        );
        assert_eq!(s.units[0].pos, end);
        assert!(s.units[1].pos[0] < end[0]);
        assert!(clearance >= 9.);
        assert!(lateral >= 8.);
    }

    fn swept(a: Point, b: Point, c: Point, d: Point) -> f32 {
        let relative = glam::Vec2::from(a) - glam::Vec2::from(b);
        let v = glam::Vec2::from(c) - glam::Vec2::from(d) - relative;
        let t = (-relative.dot(v) / v.length_squared().max(1e-9)).clamp(0., 1.);
        (relative + v * t).length()
    }

    #[test]
    fn traffic_crosses_a_bridge_in_both_directions_without_leaving_the_road() {
        for (board, start, end) in [
            (0, [-5100., 0.], [-4700., 0.]),
            (3, [-200., -1800.], [200., -1800.]),
        ] {
            let mut s = road(board);
            let east = add(&mut s, "sdf_bastion_mbt", start);
            let west = add(&mut s, "sdf_bastion_mbt", end);
            assert!(s.map().segment_open(start, end));
            assert!(s.command(0, &[east], Move(end), false));
            assert!(s.command(0, &[west], Move(start), false));
            let mut gap = f32::INFINITY;
            let mut span = 0_f32;
            for _ in 0..20 * HZ {
                let (a, b) = (s.units[0].pos, s.units[1].pos);
                s.step();
                let (c, d) = (s.units[0].pos, s.units[1].pos);
                assert!(s.map().segment_open(a, c) && s.map().segment_open(b, d));
                gap = gap.min(swept(a, b, c, d));
                span = span.max((c[1] - start[1]).abs().max((d[1] - start[1]).abs()));
                if c == end && d == start {
                    break;
                }
            }
            eprintln!(
                "Map {board} oncoming pair after {} ticks, gap {gap:.2} m, max offset {span:.2} m",
                s.tick
            );
            assert!(gap >= 10.);
            assert!(span < 12.);
            assert_eq!(s.units[0].pos, end);
            assert_eq!(s.units[1].pos, start);
        }
    }

    #[test]
    fn traffic_skirts_a_parked_ally_and_preserves_queued_orders() {
        let mut s = road(0);
        let parked = [-4900., 0.];
        add(&mut s, "sdf_bastion_mbt", parked);
        let mover = add(&mut s, "sdf_armored_transport", [-5000., 0.]);
        let via = [-4830., 0.];
        let end = [-4780., 0.];
        assert!(s.command(0, &[mover], Fast(via), false));
        assert!(s.command(0, &[mover], Reverse(end), true));
        let mut gap = f32::INFINITY;
        let mut visited = false;
        for _ in 0..12 * HZ {
            let p = s.units[1].pos;
            s.step();
            assert_eq!(s.units[0].pos, parked);
            let q = s.units[1].pos;
            assert!(s.map().segment_open(p, q));
            gap = gap.min(swept(p, parked, q, parked));
            visited |= q == via;
            if q == end {
                break;
            }
        }
        eprintln!(
            "Parked pass and reverse after {} ticks, gap {gap:.2} m",
            s.tick
        );
        assert!(visited && s.units[1].orders.is_empty());
        assert_eq!(s.units[1].pos, end);
        assert!(gap >= 9.);
    }

    #[test]
    fn traffic_splits_overlapping_starts_and_stops_short_of_occupied_ends() {
        let mut s = road(0);
        let start = [-5000., 0.];
        let a = add(&mut s, "sdf_armored_transport", start);
        let b = add(&mut s, "sdf_armored_transport", start);
        let end = [-4700., 0.];
        for id in [a, b] {
            assert!(s.command(0, &[id], Move(end), false));
        }
        for _ in 0..14 * HZ {
            s.step();
            if s.tick >= HZ {
                assert!(
                    distance(s.units[0].pos, s.units[1].pos) >= 8.,
                    "tick {} {:?} {:?}",
                    s.tick,
                    s.units[0].pos,
                    s.units[1].pos
                );
            }
        }
        assert!(
            s.units
                .iter()
                .all(|u| u.orders.is_empty() && distance(u.pos, end) < 12.)
        );
    }

    #[test]
    fn traffic_ignores_opponents_and_non_ground_friends() {
        let mut s = road(0);
        let mover = add(&mut s, "sdf_bastion_mbt", [-5000., 0.]);
        assert!(s.command(0, &[mover], Move([-4800., 0.]), false));
        let mut busy = s.clone();
        for _ in 0..3 {
            add(&mut busy, "sdf_trooper", [-4900., 0.]);
        }
        add(&mut busy, "sdf_grav_lander", [-4900., 0.]);
        busy.units[1].owner = 1;
        busy.units[1].team = 1;
        busy.units[2].mounted = Some(5);
        busy.units[3].building = Some(0);
        for _ in 0..9 * HZ {
            s.advance_units();
            busy.advance_units();
            assert_eq!(s.units[0].pos, busy.units[0].pos);
        }
        assert_eq!(s.units[0].pos, [-4800., 0.]);
    }

    #[test]
    fn traffic_ten_seats_share_five_parallel_two_way_routes() {
        let mut s = State::default();
        for seat in 2..10 {
            assert!(s.add_guest(seat % 2, catalog().starters[0].clone()));
        }
        for seat in 0..10 {
            assert!(s.apply(seat, Order::Ready));
        }
        let mut ends = Vec::new();
        for seat in 0..10 {
            for side in [-1., 1.] {
                for n in 0..8 {
                    let x = side * (85. + n as f32 * 32.);
                    let z = ((seat / 2) as f32 - 2.) * 26.;
                    let pos = [-4900. + x, z];
                    let end = [-4900. - x, z];
                    let id = add(
                        &mut s,
                        if n % 2 == 0 {
                            "sdf_bastion_mbt"
                        } else {
                            "vanguard_scout_skimmer"
                        },
                        pos,
                    );
                    let u = s.units.last_mut().unwrap();
                    u.team = seat % 2;
                    u.owner = seat;
                    assert!(s.command(seat, &[id], Move(end), false));
                    ends.push(end);
                }
            }
        }
        let mut clearance = f32::INFINITY;
        let mut time = std::time::Duration::ZERO;
        let mut prev = Vec::new();
        // Some lanes run off the pavement. At 50 km/h the longest
        // tank trip takes 40 seconds even without oncoming traffic.
        for _ in 0..65 * HZ {
            prev.clear();
            prev.extend(s.units.iter().map(|u| u.pos));
            s.tick += 1;
            let now = std::time::Instant::now();
            s.advance_units();
            time += now.elapsed();
            for (i, u) in s.units.iter().enumerate() {
                assert!(s.map().segment_open(prev[i], u.pos));
                for (j, v) in s.units[..i].iter().enumerate() {
                    if u.team == v.team && (u.pos[0] - v.pos[0]).abs() < 16. {
                        let gap = swept(prev[i], prev[j], u.pos, v.pos);
                        clearance = clearance.min(gap);
                        assert!(
                            gap + 0.001 >= super::radius(u) + super::radius(v),
                            "tick {} pair {} {} clearance {}",
                            s.tick,
                            u.id,
                            v.id,
                            gap
                        );
                    }
                }
            }
            if s.units.iter().all(|u| u.orders.is_empty()) {
                break;
            }
        }
        let done = s
            .units
            .iter()
            .zip(&ends)
            .filter(|(u, p)| u.pos == **p)
            .count();
        eprintln!(
            "{} of {} complete at tick {}. Minimum clearance {clearance:.2} m. Mean movement time {:.1} us per tick",
            done,
            s.units.len(),
            s.tick,
            time.as_secs_f64() * 1e6 / s.tick as f64
        );
        for (u, p) in s
            .units
            .iter()
            .zip(&ends)
            .filter(|(u, p)| u.pos != **p)
            .take(5)
        {
            eprintln!(
                "Stopped unit {} at {:?} -> {p:?}, next {:?}",
                u.id,
                u.pos,
                u.path.first()
            );
        }
        assert_eq!(done, s.units.len());
    }

    #[test]
    fn traffic_skips_an_unreachable_shared_road_node_only_with_a_clear_exit() {
        let mut s = road(1);
        for (pos, node) in [
            ([-20546.75, 0.57452446], [-20548.656, 0.]),
            ([-20555.297, 0.38358307], [-20551.344, 0.]),
        ] {
            add(&mut s, "sdf_transport_truck", pos);
            let u = s.units.last_mut().unwrap();
            let goal = [-20200., 0.];
            u.path = vec![node, goal];
            u.orders = vec![Fast(goal)];
        }
        for _ in 0..5 * HZ {
            let a = s.units[0].pos;
            let b = s.units[1].pos;
            s.step();
            let c = s.units[0].pos;
            let d = s.units[1].pos;
            assert!(s.map().segment_open(a, c) && s.map().segment_open(b, d));
            assert!(swept(a, b, c, d) >= 8.);
        }
        assert!(s.units.iter().all(|u| u.pos[0] > -20450.));
    }

    #[test]
    fn traffic_clears_the_gap_between_two_parked_tanks() {
        let mut s = road(0);
        let parked = [[-1200., -11700.], [-1201.1262, -11709.943]];
        for p in parked {
            add(&mut s, "sdf_bastion_mbt", p);
        }
        let id = add(&mut s, "sdf_centurion_apc", [-1209.1033, -11704.896]);
        let end = [0., -11700.];
        assert!(s.command(0, &[id], AttackMove(end), false));
        for _ in 0..6 * HZ {
            let p = s.units[2].pos;
            s.step();
            let q = s.units[2].pos;
            assert!(s.map().segment_open(p, q));
            for b in parked {
                assert!(swept(p, b, q, b) >= 9.);
            }
        }
        let pos = s.units[2].pos;
        assert!(pos[0] > -1150., "Wedged at {pos:?}");
    }

    #[test]
    fn traffic_resumes_a_queue_at_the_edge_of_an_occupied_destination() {
        let mut s = road(0);
        let center = [-4900., 0.];
        for i in 0..6 {
            let angle = i as f32 * PI / 3.;
            let p = [center[0] + 10.1 * angle.cos(), 10.1 * angle.sin()];
            add(&mut s, "sdf_bastion_mbt", p);
        }
        add(&mut s, "sdf_bastion_mbt", center);
        let id = add(&mut s, "sdf_centurion_apc", [-5000., 0.]);
        let end = [-4950., 0.];
        assert!(s.command(0, &[id], Move(center), false));
        assert!(s.command(0, &[id], Move(end), true));
        let mut nearest = f32::MAX;
        for _ in 0..8 * HZ {
            let start = s.units.last().unwrap().pos;
            s.step();
            let p = s.units.last().unwrap().pos;
            nearest = nearest.min(distance(p, center));
            for b in &s.units[..7] {
                assert!(swept(start, b.pos, p, b.pos) >= 9.);
            }
        }
        assert!(nearest < 21., "closest approach {nearest} m");
        assert_eq!(s.units.last().unwrap().pos, end);
    }

    #[test]
    fn traffic_safely_bypasses_a_parked_unit_on_a_bridge_waypoint() {
        let mut s = road(3);
        let parked = [0., -1800.];
        let finish = [120., -1800.];
        add(&mut s, "sdf_bastion_mbt", parked);
        add(&mut s, "sdf_armored_transport", [-120., -1800.]);
        s.units[1].path = vec![parked, finish];
        s.units[1].orders = vec![Fast(finish)];
        let mut again = s.clone();
        for _ in 0..11 * HZ {
            let start = s.units[1].pos;
            s.step();
            again.step();
            let end = s.units[1].pos;
            assert!(s.map().segment_open(start, end));
            assert!(swept(start, parked, end, parked) >= 9.);
            assert_eq!(again.units[1].pos, end);
        }
        assert_eq!(s.units[1].pos, finish);
        assert!(s.units[1].orders.is_empty());
    }

    #[test]
    fn traffic_convoy_keeps_its_lane_when_the_leader_is_not_slower() {
        let mut s = road(0);
        for x in [-5000., -4980.] {
            let id = add(&mut s, "sdf_transport_truck", [x, 0.]);
            assert!(s.command(0, &[id], Move([x + 200., 0.]), false));
        }
        for _ in 0..3 * HZ {
            s.step();
            assert!(s.units.iter().all(|u| u.pos[1] == 0.));
        }
    }

    #[test]
    fn traffic_shares_a_blocked_door_and_sale_gate_from_outside_the_hull() {
        let mut s = road(0);
        let gate = s.map().entries[0][1];
        let start = [gate[0] + 40., gate[1]];
        let parked = add(&mut s, "sdf_bastion_mbt", gate);
        let seller = add(&mut s, "sdf_transport_truck", start);
        assert!(s.command(0, &[seller], Sell, false));
        for _ in 0..2 * HZ {
            s.step();
        }
        assert!(
            s.index(seller).is_none(),
            "sale stalled {:?}",
            s.units[1].pos
        );
        assert_eq!(s.units[0].id, parked);
        assert_eq!(s.units[0].pos, gate);
        let mut s = road(0);
        let center = s.map().buildings[0].pos;
        let door = s.map().nearby_ground(center).unwrap();
        let start = [0, 1].map(|i| door[i] + (door[i] - center[i]) * 10. / distance(center, door));
        add(&mut s, "sdf_bastion_mbt", door);
        let squad = add(&mut s, "sdf_trooper", start);
        assert!(s.command(0, &[squad], Garrison(0), false));
        for _ in 0..4 * HZ {
            s.step();
            if s.units[1].building.is_some() {
                break;
            }
            assert!(distance(s.units[1].pos, door) >= 7.);
        }
        assert_eq!(s.units[1].building, Some(0));
        assert!(s.tick >= 2 * HZ);
    }

    #[test]
    fn traffic_opposing_carriers_pass_on_the_ward_bend() {
        let mut s = road(1);
        // Start 8.58 m apart on the same lane approaching the Glaziers Row bend.
        let street = s
            .map()
            .districts(s.map_id)
            .layout(4)
            .avenue
            .map(|p| p * (s.map().size / 100.));
        let bend = street[5];
        let east = (street[6] - bend).normalize();
        add(&mut s, "sdf_armored_transport", (bend + east * 30.).into());
        add(&mut s, "sdf_wheeled_apc_mk1", (bend + east * 21.42).into());
        assert!(s.units.iter().all(|u| s.map().paved(u.pos)));
        s.units[0].orders = vec![Sell];
        s.units[0].returning = true;
        s.units[0].path = vec![bend.into(), street[4].into()];
        s.units[1].orders = vec![AttackMove(street[7].into())];
        s.units[1].path = vec![street[6].into(), street[7].into()];
        for _ in 0..5 * HZ {
            let (a, b) = (s.units[0].pos, s.units[1].pos);
            s.step();
            let (c, d) = (s.units[0].pos, s.units[1].pos);
            assert!(s.map().segment_open(a, c) && s.map().segment_open(b, d));
            assert!(swept(a, b, c, d) >= 8.);
        }
        assert!(s.units[0].pos[0] < bend.x - 18. && s.units[1].pos[0] > bend.x + 82.);
    }
}
