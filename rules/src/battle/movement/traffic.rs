//! Local passing and clearance for allied ground traffic and wrecks.

use super::*;
use glam::Vec2;

// Hull widths in metres. The clearance belongs to gameplay, independent
// of the camera zoom, selection circles or cosmetic barrel extensions.
pub(in crate::battle) fn radius(u: &Unit) -> f32 {
    if u.on_foot() {
        2.1
    } else {
        chassis_radius(u.data())
    }
}

fn chassis_radius(data: &UnitType) -> f32 {
    match data.category.as_str() {
        "TNK" | "ART" => 5.,
        "AA" => 4.5,
        _ => 4.,
    }
}

impl Wreck {
    pub fn radius(&self) -> f32 {
        chassis_radius(&catalog().units[self.kind])
    }
}

// Flank assignment can swap any two destinations. Leave enough room
// for the widest hull to approach a neighbour in either slot.
pub(super) fn formation_spacing(u: &Unit) -> f32 {
    2. * radius(u) + PASS_MARGIN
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
            Traffic::new(&self.units, &self.wrecks).steer(&actor, self.map(), goal, step.into()),
            Step::Arrived
        )
    }
}

pub(super) enum Step {
    Direct,
    // Keep the tangent separate. At low speeds rounding the next position
    // to a map coordinate can turn a diagonal into an axis-aligned step.
    Pass { point: Point, axis: Vec2 },
    Wait,
    Arrived,
}

struct Body {
    start: Vec2,
    end: Vec2,
    destination: Vec2,
    id: u32,
    // Wrecks are neutral and have no corresponding live unit.
    team: Option<usize>,
    radius: f32,
    boarding: Option<u32>,
    travel: Vec2,
}

impl Body {
    fn blocks(&self, u: &Unit) -> bool {
        match self.team {
            None => u.leaves_wreck(),
            Some(team) => {
                team == u.team
                    && self.id != u.id
                    && self.radius > 0.
                    && boarding(u) != Some(self.id)
                    && self.boarding != Some(u.id)
            }
        }
    }
}

fn pace(u: &Unit) -> f32 {
    let data = u.data();
    data.road_mps()
        * data.speed_factor(u.veterancy)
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
    // The yard fits its models to individual bays. Its driver IDs are
    // one-based indices into this tick's traffic snapshot.
    preview: bool,
}

// A tank may have to turn around, brake for each corner, then line up
// with a reserved spot. Keep that spot until it can round the truck.
pub(super) const APPROACH_TIME: u32 = 30 * HZ;
const LOOK: f32 = 40.;
const PASS_MARGIN: f32 = 0.65;

impl State {
    fn wreck_space(&self, u: &Unit, p: Point, margin: f32) -> bool {
        // A transportable vehicle is still mounted during the exit check.
        !u.data().leaves_wreck()
            || self.wrecks.iter().all(|w| {
                Vec2::from(w.pos).distance_squared(p.into())
                    >= (radius(u) + w.radius() + margin).powi(2)
            })
    }

    // Reserve separate positions for orders issued together. Ignore hostile
    // bodies here just as we do for steering, even if they are visible.
    pub(super) fn supply_space(&self, u: &Unit, p: Point) -> bool {
        if u.can_fly() {
            return true;
        }
        // Recheck the slot on approach. A distant order must not reveal
        // wrecks in unexplored ground through the route it reserves.
        if distance(u.pos, p) <= LOOK && !self.wreck_space(u, p, PASS_MARGIN) {
            return false;
        }
        self.units.iter().all(|other| {
            if other.team != u.team
                || other.id == u.id
                || !other.present()
                || other.building.is_some()
                || other.airborne()
            {
                return true;
            }
            let reserved = other.path.last().copied().unwrap_or(other.pos);
            distance(reserved, p) >= radius(u) + radius(other) + PASS_MARGIN
        })
    }

    pub(super) fn supply_destination(&self, u: &Unit, target: &Unit) -> Option<Point> {
        let (source, _) = u.supply_pair(target)?;
        let range = source.data().supply_radius();
        let grouped = !u.can_fly()
            && u.elapsed < APPROACH_TIME
            && self.units.iter().any(|other| {
                other.id != u.id
                    && other.team == u.team
                    && other.present()
                    && !other.can_fly()
                    && other.orders.iter().any(|order| {
                        matches!(order,
                            Resupply(id) | Refilling { fob: id, .. } if *id == target.id
                        )
                    })
            });
        let center = Vec2::from(target.pos);
        let angle = (Vec2::from(u.pos) - center).to_angle();
        let gap = formation_spacing(u);
        let outer = range - 0.5;
        let spacing = if u.data().tracked() { 1.25 } else { 1.5 };
        let inner = (outer - spacing * gap).max(radius(u) + radius(target) + PASS_MARGIN);
        // Fill the inside first. On the rim, start opposite the approach
        // so later arrivals still have a clear lane. A lone unit stops near-side.
        let rim = if grouped { angle + PI } else { angle };
        let rings = grouped
            .then_some((inner, angle, 1))
            .into_iter()
            // A finer last pass finds gaps between irregularly parked allies.
            .chain([(outer, rim, 1), (outer, angle, 8)]);
        for (r, bearing, samples) in rings {
            if distance(u.pos, target.pos) <= r + 0.5 {
                return None;
            }
            // Space hulls by chord length. Everyone in the group searches
            // the same slots, starting with the one nearest the bearing.
            let slots = (PI / (gap / (2. * r)).asin()).floor() as i32;
            let count = slots * samples;
            let step = 2. * PI / count as f32;
            let start = if grouped {
                (bearing / step).round() * step
            } else {
                bearing
            };
            // Search the nearer of each pair first so files approaching
            // from opposite flanks don't cross in front of one another.
            let side = if bearing >= start { 1 } else { -1 };
            if let Some(p) = std::iter::once(0)
                .chain((1..=count / 2).flat_map(|n| [n * side, -n * side]))
                .map(|n| (center + Vec2::from_angle(start + n as f32 * step) * r).to_array())
                .find(|&p| {
                    p.iter().all(|v| v.abs() <= self.map().size * 0.5)
                        && (u.can_fly() || self.map().walkable(p))
                        && self.supply_space(u, p)
                })
            {
                return Some(p);
            }
        }
        self.map().nearby_ground(target.pos)
    }

    // Route the final approach around the parked line instead of cutting
    // through it to reach a reservation on the opposite side.
    pub(super) fn supply_route(&self, u: &Unit, center: Point, goal: Point) -> Vec<Point> {
        let center = Vec2::from(center);
        let to = Vec2::from(goal) - center;
        let from = Vec2::from(u.pos) - center;
        // Keep the inner approach tight. For larger rings, swing wider
        // to reduce the number of stops to pivot around the parked line.
        let gap = formation_spacing(u);
        let wide = u.data().tracked() && to.length() > 2. * gap;
        let r = to.length() + gap * if wide { 2.5 } else { 1.2 };
        let turn = from.angle_to(to);
        let tangent = (r / from.length()).min(1.).acos();
        if u.can_fly() || turn.abs() < tangent + PI / 6. {
            return u.route_to(self.map(), goal);
        }
        let arc = if u.data().tracked() { PI / 4. } else { PI / 5. };
        let steps = ((turn.abs() - tangent) / arc).ceil() as i32;
        let mut path = vec![goal];
        for i in 0..=steps {
            let angle =
                to.to_angle() - turn.signum() * (turn.abs() - tangent) * i as f32 / steps as f32;
            let p = (center + Vec2::from_angle(angle) * r).to_array();
            if !self.map().walkable(p) || !self.map().segment_open(p, *path.last().unwrap()) {
                return u.route_to(self.map(), goal);
            }
            path.push(p);
        }
        let mut route = u.route_to(self.map(), path.pop().unwrap());
        if route.is_empty() {
            return u.route_to(self.map(), goal);
        }
        route.extend(path.into_iter().rev());
        route
    }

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
                && self.wreck_space(squad, p, 0.05)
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
    pub(in crate::battle) fn new(units: &[Unit], wrecks: &[Wreck]) -> Self {
        let mut bodies = Vec::with_capacity(units.len() + wrecks.len());
        let mut by_x = Vec::with_capacity(units.len() + wrecks.len());
        for (i, u) in units.iter().enumerate() {
            let grounded =
                u.present() && u.close.flight_ticks == 0 && !u.airborne() && u.building.is_none();
            if grounded {
                by_x.push(i);
            }
            bodies.push(Body {
                start: u.pos.into(),
                end: u.pos.into(),
                destination: u.path.last().copied().unwrap_or(u.pos).into(),
                id: u.id,
                team: Some(u.team),
                radius: if grounded { radius(u) } else { 0. },
                boarding: boarding(u),
                travel: u.path.first().map_or(Vec2::ZERO, |&p| {
                    (Vec2::from(p) - Vec2::from(u.pos)).normalize_or_zero() * pace(u)
                }),
            });
        }
        // Keep unit indices stable for contact resolution. The same sweep
        // and passing tangents used for parked allies work for either side.
        for wreck in wrecks {
            let pos = wreck.pos.into();
            by_x.push(bodies.len());
            bodies.push(Body {
                start: pos,
                end: pos,
                destination: pos,
                id: wreck.id,
                team: None,
                radius: wreck.radius(),
                boarding: None,
                travel: Vec2::ZERO,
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
        Self {
            bodies,
            by_x,
            preview: false,
        }
    }

    pub(super) fn preview(units: &[Unit], radii: impl Iterator<Item = f32>) -> Self {
        let mut traffic = Self::new(units, &[]);
        traffic.preview = true;
        for (body, radius) in traffic.bodies.iter_mut().zip(radii) {
            if body.radius > 0. {
                body.radius = body.radius.max(radius);
            }
        }
        traffic
    }

    fn actor_radius(&self, u: &Unit) -> f32 {
        if self.preview {
            self.bodies[u.id as usize - 1].radius
        } else {
            radius(u)
        }
    }

    pub(in crate::battle) fn start(&self, i: usize) -> Vec2 {
        self.bodies[i].start
    }

    pub(super) fn record_motion(&self, units: &mut [Unit]) {
        for (u, body) in units.iter_mut().zip(&self.bodies) {
            let step = Vec2::from(u.pos) - body.start;
            // Boarding and entering a building can snap to a different point.
            let limit = (u.data().road_mps().max(u.data().field_mps()) * 1.5 * STEP).max(1.);
            u.last_step = if u.present() && step.length_squared() <= limit * limit {
                step.into()
            } else {
                [0.; 2]
            };
        }
    }

    pub(in crate::battle) fn nearby_enemies(
        &self,
        i: usize,
        range: f32,
    ) -> impl Iterator<Item = usize> + '_ {
        let b = &self.bodies[i];
        let lo = self
            .by_x
            .partition_point(|&j| self.bodies[j].start.x < b.start.x - range);
        self.by_x[lo..]
            .iter()
            .copied()
            .take_while(move |&j| self.bodies[j].start.x <= b.start.x + range)
            .filter(move |&j| {
                let other = &self.bodies[j];
                other.team.is_some()
                    && other.team != b.team
                    && (other.start.y - b.start.y).abs() <= range
            })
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
            b.blocks(u)
                && b.travel == Vec2::ZERO
                && b.start.distance_squared(door) < gap * gap
                && b.start.distance_squared(pos) <= (gap + pace(u) * STEP + 0.1).powi(2)
                && pos.distance_squared(door) <= (gap + 2.).powi(2)
        }) && map.segment_open(u.pos, goal)
    }

    // The curved step can differ from the requested passing tangent.
    pub(super) fn clear_step(&self, u: &Unit, point: Point) -> bool {
        self.clear_segment(u, u.pos, point)
    }

    pub(super) fn clear_segment(&self, u: &Unit, from: Point, point: Point) -> bool {
        let pos = Vec2::from(from);
        let motion = Vec2::from(point) - pos;
        self.bodies
            .iter()
            .all(|b| !b.blocks(u) || clear(pos, motion, b, self.actor_radius(u) + b.radius))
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
        let r = self.actor_radius(u);
        let look = LOOK.max(r * 5.);
        let lo = self
            .by_x
            .partition_point(|&i| self.bodies[i].start.x < pos.x - look);
        let hi = self
            .by_x
            .partition_point(|&i| self.bodies[i].start.x <= pos.x + look);
        if hi - lo < 2 {
            return Step::Direct;
        }
        let nearby = self.by_x[lo..hi]
            .iter()
            .map(|&i| &self.bodies[i])
            .filter(|b| b.start.distance_squared(pos) < look * look && b.blocks(u));
        let mut neighbors = nearby.peekable();
        if neighbors.peek().is_none() {
            return Step::Direct;
        }
        let goal = Vec2::from(goal);
        let forward = (goal - pos).normalize_or_zero();
        let speed = pace(u);
        let motion = Vec2::from(step) - pos;
        let stride = motion.length();
        let mut blocker = None;
        // A tracked vehicle must finish pivoting before it can pass.
        // Supply slots are already reserved at close quarters. Using the
        // full passing corridor there would keep vehicles outside the ring.
        let passing =
            u.data().tracked() && !matches!(u.orders.first(), Some(Resupply(_) | Refilling { .. }));
        let lookahead = if passing {
            // Check a hull width plus the passing margin. A longer tangent
            // can run into the next lane after the tank has already cleared
            // the blocker. When parking in a tight group, plan far enough
            // ahead to get around the whole row.
            let parking = neighbors
                .clone()
                .any(|b| b.destination.distance_squared(goal) < (2. * (r + b.radius)).powi(2));
            let reach = if parking { LOOK * 0.5 } else { 2. * r + 3. };
            (goal - pos).length().min(reach)
        } else {
            stride
        };
        let mut closest = look * look;
        let mut direct = true;
        let mut covered = false;
        let mut parked_nearby = 0;
        let destination =
            u.path.len() == 1 && u.orders.first().and_then(|a| a.waypoint()).is_some();
        let mut at_edge = false;
        for other in neighbors.clone() {
            let gap = r + other.radius;
            let offset = other.start - pos;
            let d2 = offset.length_squared();
            let ahead = forward.dot(offset);
            let from_goal = goal.distance_squared(other.start);
            let near_goal = from_goal < gap * gap;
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
            let close_to_goal =
                destination && goal.distance_squared(pos) < (2. * gap + stride + 3.).powi(2);
            // A wheeled convoy can run out of room to turn into a row of
            // intermediate slots before anyone parks. Continue only from
            // beside the ally occupying our slot, with another leg queued.
            if destination
                && near_body
                && near_goal
                && u.data().wheeled()
                && u.orders.get(1).and_then(|a| a.waypoint()).is_some()
                && goal.distance_squared(pos) < gap * gap
                && goal.distance_squared(other.destination) < (gap * 2.).powi(2)
                && map.segment_open(u.pos, goal.into())
            {
                return Step::Arrived;
            }
            if occupied && destination {
                if near_body {
                    return Step::Arrived;
                }
                covered |= close_to_goal;
            }
            if close_to_goal
                && other.travel == Vec2::ZERO
                && d2.min(from_goal) < (gap * 1.5).powi(2)
            {
                parked_nearby += 1;
            }
            // Slow vehicles can travel less than the steering margin per tick.
            at_edge |= d2 <= (gap + stride + PASS_MARGIN).powi(2)
                && ahead > 0.
                && other.travel == Vec2::ZERO;
            let blocked = !clear(pos, motion, other, gap)
                || lookahead > stride && !clear(pos, forward * lookahead, other, gap);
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
        // A tight formation can also surround an empty slot before its
        // owner arrives. Finish at the edge if the approach is blocked.
        if u.data().wheeled()
            && parked_nearby > 0
            && pos.distance_squared(goal) < 1.
            && u.orders
                .get(1)
                .is_none_or(|order| !matches!(order, Face(_)))
            && map.segment_open(u.pos, goal.into())
        {
            // A passing arc can end beside the parking mark with no
            // clearance to circle back for the last fraction of a metre.
            return Step::Arrived;
        }
        // A tracked vehicle planning a pivot sees a blocker before it
        // reaches the hull. Keep closing on an empty slot until within
        // two formation spacings, even if the passing corridor is full.
        let pivot_blocked = passing
            && closest < (2. * r + 3.).powi(2)
            && (covered || pos.distance_squared(goal) < (2. * formation_spacing(u)).powi(2));
        if (at_edge || pivot_blocked)
            && (covered || blocker.is_some() && parked_nearby >= 3)
            && map.segment_open(u.pos, goal.into())
        {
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
            // A pivot takes time. Reject tangents that would immediately
            // demand a second pivot around the next hull.
            if passing
                && !neighbors
                    .clone()
                    .all(|b| clear(pos, axis * lookahead, b, r + b.radius))
            {
                return None;
            }
            (neighbors
                .clone()
                .all(|b| clear(pos, q - pos, b, r + b.radius))
                && map.segment_open(u.pos, q.into()))
            .then_some(Step::Pass {
                point: q.into(),
                axis,
            })
        };
        let preferred = direction * cos + tangent * sin;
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
            // A tracked hull needs time to accelerate after pivoting.
            // Keep the tangent when it clears every hull in the pocket.
            if passing
                && closest >= (r + other.radius).powi(2)
                && preferred.dot(forward) >= -0.1
                && let Some(step) = can_take(preferred)
            {
                return step;
            }
            let reach = (goal - pos).length().min(LOOK * 0.5);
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
            // A wheeled pair leaving a shared reinforcement gate needs to
            // hold opposite steering locks until the hulls have separated.
            if u.data().wheeled() {
                let away = if closest < 0.01 {
                    forward.perp() * side
                } else {
                    -direction
                };
                if let Some(step) = can_take((forward + away).normalize_or(away)) {
                    return step;
                }
            }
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
            preferred,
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
        if passing {
            for reach in [lookahead, 1., stride] {
                for n in 0..=36 {
                    for sign in [side, -side] {
                        let axis = forward.rotate(Vec2::from_angle(sign * n as f32 * PI / 36.));
                        let q = pos + axis * stride;
                        if neighbors.clone().all(|b| {
                            clear(pos, axis * reach, b, r + b.radius)
                                && clear(pos, q - pos, b, r + b.radius)
                        }) && map.segment_open(u.pos, q.into())
                        {
                            return Step::Pass {
                                point: q.into(),
                                axis,
                            };
                        }
                    }
                }
            }
            return Step::Wait;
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
        for x in [-2210., -2200., -2190.] {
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
    fn point_move_packs_guns_and_trucks_with_just_hull_clearance() {
        let mut s = road(0);
        let truck = "sdf_transport_truck";
        let gun = "sdf_light_howitzer";
        let ids = [
            add(&mut s, truck, [-8040., 0.]),
            add(&mut s, gun, [-8000., 0.]),
            add(&mut s, truck, [-7980., -30.]),
            add(&mut s, truck, [-7960., 0.]),
            add(&mut s, gun, [-7920., 0.]),
        ];
        let center = [-7980., -120.];
        assert!(s.command(0, &ids, Move(center), false));
        assert_eq!(s.units[0].orders, [Move(center)]);
        let goals: Vec<_> = s
            .units
            .iter()
            .map(|u| u.orders[0].waypoint().unwrap())
            .collect();
        eprintln!("Group destinations {goals:?}");
        for (i, &goal) in goals.iter().enumerate() {
            assert!(distance(goal, center) <= 11., "{goal:?}");
            for (j, &other) in goals[..i].iter().enumerate() {
                assert!(
                    distance(goal, other)
                        >= super::radius(&s.units[i]) + super::radius(&s.units[j])
                );
            }
        }
        for _ in 0..120 * HZ {
            s.step();
            check_clear_ground(&s);
            if s.units.iter().all(|u| u.orders.is_empty()) {
                break;
            }
        }
        for u in &s.units {
            assert!(
                u.orders.is_empty() && distance(u.pos, center) <= 12.,
                "{} stopped at {:?}",
                u.id,
                u.pos
            );
        }
    }

    #[test]
    fn a_compact_group_can_complete_a_queued_move_through_its_own_ranks() {
        for kind in ["sdf_trooper", "sdf_transport_truck", "sdf_tremor_cannon"] {
            let mut s = road(0);
            let ids: Vec<_> = (0..10)
                .map(|i| add(&mut s, kind, [-8100. + 25. * i as f32, 0.]))
                .collect();
            let first = [-7980., -120.];
            let second = [-7780., 0.];
            assert!(s.command(0, &ids, Move(first), false));
            assert!(s.command(0, &ids, Move(second), true));
            let pitch = super::formation_spacing(&s.units[0]);
            for u in &s.units {
                for (order, center) in u.orders.iter().zip([first, second]) {
                    assert!(distance(order.waypoint().unwrap(), center) <= 2. * pitch + 0.01);
                }
            }
            for _ in 0..150 * HZ {
                s.step();
                check_clear_ground(&s);
                if s.units.iter().all(|u| u.orders.is_empty()) {
                    break;
                }
            }
            for u in &s.units {
                assert!(
                    u.orders.is_empty() && distance(u.pos, second) <= 3. * pitch,
                    "{kind} {} stopped at {:?}, orders {:?}",
                    u.id,
                    u.pos,
                    u.orders
                );
            }
        }
    }

    #[test]
    fn fast_group_move_reserves_one_compact_slot_per_tow_and_room_to_unhitch() {
        let mut s = road(0);
        let mut ids = vec![];
        for x in [-2300., -2250., -2200.] {
            let truck = add(&mut s, "sdf_transport_truck", [x, 0.]);
            let gun = add(&mut s, "sdf_light_howitzer", [x - 10.5, 0.]);
            s.units.last_mut().unwrap().last_tow = Some(truck);
            ids.extend([truck, gun]);
        }
        let goal = [-1980., 0.];
        assert!(s.command(0, &ids, Fast(goal), false));
        for [truck, gun] in s.units.as_chunks::<2>().0 {
            assert_eq!(truck.orders, [Pickup(gun.id)]);
            assert_eq!(gun.orders[0], Mount(truck.id));
            assert!(distance(gun.orders[1].waypoint().unwrap(), goal) < 11.);
        }
        for _ in 0..60 * HZ {
            s.step();
            if s.units.iter().all(|u| u.orders.is_empty()) {
                break;
            }
        }
        check_clear_ground(&s);
        for u in &s.units {
            assert!(
                u.orders.is_empty() && distance(u.pos, goal) <= 23.,
                "Unit {} at {:?} with {:?}",
                u.id,
                u.pos,
                u.orders
            );
        }
    }

    #[test]
    fn convoys_can_cross_the_channel_in_either_direction_without_driving_on_water() {
        for (start, end) in [(3080_f32, 1100_f32), (1100., 3080.)] {
            for side in [-1., 1.] {
                let mut s = road(0);
                let ids: Vec<_> = (0..5)
                    .map(|i| {
                        add(
                            &mut s,
                            "sdf_transport_truck",
                            [side * (start + (start - end).signum() * 18. * i as f32), 0.],
                        )
                    })
                    .collect();
                let goal = [end * side, 0.];
                assert!(s.map().shore(s.units[0].pos) > 0. && s.map().shore(goal) > 0.);
                assert!(!s.command(0, &ids, Move([side * 2200., 45.]), false));
                assert!(s.command(0, &ids, Fast(goal), false));
                for _ in 0..120 * HZ {
                    let prev = s.units.iter().map(|u| u.pos).collect::<Vec<_>>();
                    s.step();
                    for (p, u) in prev.into_iter().zip(&s.units) {
                        assert!(s.map().segment_open(p, u.pos), "{p:?} -> {:?}", u.pos);
                    }
                    if s.units.iter().all(|u| u.orders.is_empty()) {
                        break;
                    }
                }
                for unit in &s.units {
                    assert!(
                        unit.orders.is_empty() && distance(unit.pos, goal) < 25.,
                        "{:?} stalled at {:?}",
                        unit.id,
                        unit.pos
                    );
                }
            }
        }
    }

    #[test]
    fn convoy_overtakes_and_keeps_assigned_formation_slots() {
        let mut s = road(0);
        let slots = vec![
            (add(&mut s, "sdf_bastion_mbt", [-2200., 0.]), [-1880., 0.]),
            (
                add(&mut s, "vanguard_scout_skimmer", [-2240., 0.]),
                [-1820., 0.],
            ),
            (
                add(&mut s, "sdf_transport_truck", [-2260., 0.]),
                [-1850., 0.],
            ),
        ];
        assert!(s.apply(
            0,
            Order::Formation {
                queue: false,
                movement: Travel::Normal,
                slots: slots.clone(),
            }
        ));
        let mut passed = false;
        for _ in 0..32 * HZ {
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
        let runner = add(&mut s, "vanguard_scout_skimmer", [-2200., 0.]);
        let lead = add(&mut s, "sdf_bastion_mbt", [-2150., 0.]);
        let end = [-1900., 0.];
        assert!(s.command(0, &[runner], Move(end), false));
        assert!(s.command(0, &[lead], Move([-800., 0.]), false));
        let mut clearance = f32::INFINITY;
        let mut lateral = 0_f32;
        for _ in 0..10 * HZ {
            let (a, b) = (s.units[0].pos, s.units[1].pos);
            let nose = glam::Vec2::from_angle(s.units[0].heading);
            s.step();
            let p = s.units[0].pos;
            let motion = glam::Vec2::from(p) - glam::Vec2::from(a);
            let forward = s.units[0].data().road_mps() * STEP;
            assert!(nose.perp_dot(motion).abs() <= forward / 3. + 0.001);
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

    fn road_with_wreck(pos: Point) -> State {
        let mut s = road(0);
        add(&mut s, "sdf_bastion_mbt", pos);
        s.units[0].hp = 0.;
        assert!(s.finish_damage(0, 0, 1));
        s.step();
        s
    }

    #[test]
    fn both_sides_drive_around_a_wreck_but_troops_can_cross_it() {
        let wreck = [-2100., 0.];
        for (kind, team, gap) in [
            ("sdf_bastion_mbt", 0, 10.),
            ("sdf_transport_truck", 1, 9.),
            ("sdf_scout_walker", 0, 9.),
            ("vanguard_spur", 1, 9.),
            ("vanguard_scout_skimmer", 1, 9.),
            ("sdf_trooper", 1, 0.),
        ] {
            let mut s = road_with_wreck(wreck);
            let id = add(&mut s, kind, [-2200., 0.]);
            s.units[0].owner = team;
            s.units[0].team = team;
            let end = [-2000., 0.];
            assert!(s.command(team, &[id], Move(end), false));
            let mut clearance = f32::INFINITY;
            for _ in 0..60 * HZ {
                let p = s.units[0].pos;
                s.step();
                let q = s.units[0].pos;
                assert!(s.map().segment_open(p, q));
                clearance = clearance.min(swept(p, wreck, q, wreck));
                if s.units[0].orders.is_empty() {
                    break;
                }
            }
            eprintln!(
                "{kind}: minimum distance to wreck {clearance:.2} m, {} ticks",
                s.tick
            );
            assert_eq!(s.units[0].pos, end, "{kind}");
            assert!(clearance >= gap, "{kind} only cleared {clearance} m");
            if gap == 0. {
                assert!(clearance < 0.01);
            }
        }
    }

    #[test]
    fn a_wreck_occupies_a_vehicle_waypoint_without_becoming_a_ram_target() {
        let wreck = [-2100., 0.];
        let mut s = road_with_wreck(wreck);
        let id = add(&mut s, "sdf_transport_truck", [-2200., 0.]);
        assert!(s.command(0, &[id], Fast(wreck), false));
        for _ in 0..20 * HZ {
            s.step();
            if s.units[0].orders.is_empty() {
                break;
            }
        }
        let truck = &s.units[0];
        assert!(truck.orders.is_empty());
        assert!((9.0..10.).contains(&distance(wreck, truck.pos)));
        assert!(s.completed_occupied_waypoint(truck, Fast(wreck)));
        let traffic = Traffic::new(&s.units, &s.wrecks);
        assert_eq!(traffic.nearby_enemies(0, 18.).count(), 0);
        assert!(!s.supply_space(truck, wreck));
        assert_ne!(s.clear_exit(truck, wreck, 0., 0., None), Some(wreck));
    }

    #[test]
    fn traffic_crosses_a_bridge_in_both_directions_without_leaving_the_road() {
        for (board, start, end) in [
            (0, [-2300., 0.], [-1900., 0.]),
            (3, [-200., -800.], [200., -800.]),
        ] {
            let mut s = road(board);
            let east = add(&mut s, "sdf_bastion_mbt", start);
            let west = add(&mut s, "sdf_bastion_mbt", end);
            assert!(s.map().segment_open(start, end));
            assert!(s.command(0, &[east], Move(end), false));
            assert!(s.command(0, &[west], Move(start), false));
            let mut gap = f32::INFINITY;
            let mut span = 0_f32;
            for _ in 0..32 * HZ {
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
        let parked = [-2100., 0.];
        add(&mut s, "sdf_bastion_mbt", parked);
        let mover = add(&mut s, "sdf_armored_transport", [-2200., 0.]);
        let via = [-2030., 0.];
        let end = [-1980., 0.];
        assert!(s.command(0, &[mover], Fast(via), false));
        assert!(s.command(0, &[mover], Reverse(end), true));
        let mut gap = f32::INFINITY;
        let mut visited = false;
        for _ in 0..30 * HZ {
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
        let start = [-2200., 0.];
        let a = add(&mut s, "sdf_armored_transport", start);
        let b = add(&mut s, "sdf_armored_transport", start);
        let end = [-1900., 0.];
        for id in [a, b] {
            assert!(s.command(0, &[id], Move(end), false));
        }
        for _ in 0..18 * HZ {
            s.step();
            if s.tick >= 3 * HZ {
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
        let mover = add(&mut s, "sdf_bastion_mbt", [-2200., 0.]);
        assert!(s.command(0, &[mover], Move([-2000., 0.]), false));
        let mut busy = s.clone();
        for _ in 0..3 {
            add(&mut busy, "sdf_trooper", [-2100., 0.]);
        }
        add(&mut busy, "sdf_grav_lander", [-2100., 0.]);
        busy.units[1].owner = 1;
        busy.units[1].team = 1;
        busy.units[2].mounted = Some(5);
        busy.units[3].building = Some(0);
        for _ in 0..13 * HZ {
            s.advance_units();
            busy.advance_units();
            assert_eq!(s.units[0].pos, busy.units[0].pos);
        }
        assert_eq!(s.units[0].pos, [-2000., 0.]);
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
                    let pos = [-9000. + x, z];
                    let end = [-9000. - x, z];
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
        // Off-road tanks need 40 s in an empty lane, then additional
        // time to pivot and accelerate past successive oncoming hulls.
        for _ in 0..135 * HZ {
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
    fn the_first_millimetre_of_a_pass_keeps_the_same_tangent_as_a_full_step() {
        let mut s = road(0);
        let id = add(&mut s, "sdf_bastion_mbt", [-9000., 0.]);
        add(&mut s, "sdf_bastion_mbt", [-8980., 0.]);
        let goal = [-8850., 0.];
        assert!(s.command(0, &[id], Move(goal), false));
        let tank = &s.units[0];
        let traffic = Traffic::new(&s.units, &s.wrecks);
        let tangent = |step| {
            let next = [tank.pos[0] + step, 0.];
            let super::Step::Pass { axis, .. } = traffic.steer(tank, s.map(), goal, next) else {
                panic!("expected a passing tangent");
            };
            axis
        };
        let start = tangent(0.5 * tank.data().acceleration_mps2 * STEP * STEP);
        assert_eq!(start, tangent(tank.data().road_mps() * STEP));
        assert!((start.y.abs() * 20. - super::formation_spacing(tank)).abs() < 0.001);
    }

    #[test]
    fn tank_rounds_a_parked_ally_between_occupied_lanes() {
        let mut s = road(0);
        let id = add(&mut s, "sdf_bastion_mbt", [-8927., 24.5]);
        for y in [0., 26., 52.] {
            add(&mut s, "sdf_bastion_mbt", [-8915., y]);
        }
        let end = [-8851., 26.];
        assert!(s.command(0, &[id], Move(end), false));
        for _ in 0..18 * HZ {
            s.step();
            check_clear_ground(&s);
            if s.units[0].orders.is_empty() {
                break;
            }
        }
        assert_eq!(s.units[0].pos, end);
    }

    #[test]
    fn traffic_skips_an_unreachable_shared_road_node_only_with_a_clear_exit() {
        let mut s = road(1);
        for (pos, node) in [
            ([-9146.75, 0.57452446], [-9148.656, 0.]),
            ([-9155.297, 0.38358307], [-9151.344, 0.]),
        ] {
            add(&mut s, "sdf_transport_truck", pos);
            let u = s.units.last_mut().unwrap();
            let goal = [-8800., 0.];
            u.path = vec![node, goal];
            u.orders = vec![Fast(goal)];
        }
        for _ in 0..8 * HZ {
            let a = s.units[0].pos;
            let b = s.units[1].pos;
            s.step();
            let c = s.units[0].pos;
            let d = s.units[1].pos;
            assert!(s.map().segment_open(a, c) && s.map().segment_open(b, d));
            assert!(swept(a, b, c, d) >= 8.);
        }
        assert!(s.units.iter().all(|u| u.pos[0] > -9050.));
    }

    #[test]
    fn traffic_clears_the_gap_between_two_parked_tanks() {
        let mut s = road(0);
        let parked = [[-2200., 0.], [-2201.1262, -9.943]];
        for p in parked {
            add(&mut s, "sdf_bastion_mbt", p);
        }
        let id = add(&mut s, "sdf_centurion_apc", [-2209.1033, -4.896]);
        let end = [0., 0.];
        assert!(s.command(0, &[id], Move(end), false));
        for _ in 0..20 * HZ {
            let p = s.units[2].pos;
            s.step();
            let q = s.units[2].pos;
            assert!(s.map().segment_open(p, q));
            for b in parked {
                assert!(swept(p, b, q, b) >= 9.);
            }
        }
        let pos = s.units[2].pos;
        assert!(pos[0] > -2150., "Wedged at {pos:?}");
    }

    #[test]
    fn traffic_resumes_a_queue_at_the_edge_of_an_occupied_destination() {
        let mut s = road(0);
        let center = [-2100., 0.];
        for i in 0..6 {
            let angle = i as f32 * PI / 3.;
            let p = [center[0] + 10.1 * angle.cos(), 10.1 * angle.sin()];
            add(&mut s, "sdf_bastion_mbt", p);
        }
        add(&mut s, "sdf_bastion_mbt", center);
        let id = add(&mut s, "sdf_centurion_apc", [-2200., 0.]);
        let end = [-2150., 0.];
        assert!(s.command(0, &[id], Move(center), false));
        assert!(s.command(0, &[id], Move(end), true));
        let mut nearest = f32::MAX;
        for _ in 0..33 * HZ {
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
        let parked = [0., -800.];
        let finish = [120., -800.];
        add(&mut s, "sdf_bastion_mbt", parked);
        add(&mut s, "sdf_armored_transport", [-120., -800.]);
        s.units[1].path = vec![parked, finish];
        s.units[1].orders = vec![Fast(finish)];
        let mut again = s.clone();
        for _ in 0..20 * HZ {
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
        for x in [-2200., -2180.] {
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
        for _ in 0..10 * HZ {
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
        s.units[1].orders = vec![Move(street[7].into())];
        s.units[1].path = vec![street[6].into(), street[7].into()];
        for _ in 0..16 * HZ {
            let (a, b) = (s.units[0].pos, s.units[1].pos);
            s.step();
            let (c, d) = (s.units[0].pos, s.units[1].pos);
            assert!(s.map().segment_open(a, c) && s.map().segment_open(b, d));
            assert!(swept(a, b, c, d) >= 8.);
        }
        assert!(s.units[0].pos[0] < bend.x - 18. && s.units[1].pos[0] > bend.x + 82.);
    }
}
