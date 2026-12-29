//! A single Mount request can put both units in motion. Each participant
//! moves on its own turn, using the usual speed, terrain and traffic checks.
use super::*;
use glam::Vec2;
use std::collections::{HashMap, VecDeque};

impl Unit {
    // Measure the same fast route that Pickup will follow, even before the
    // order is installed. An empty route is only valid at boarding range.
    fn pickup_route(&self, map: &maps::Map, from: Point, to: Point) -> Option<(f32, Vec<Point>)> {
        let gap = distance(from, to);
        if gap < BOARDING_RANGE {
            return Some((gap, Vec::new()));
        }
        let path = self.route_from(map, from, to, true);
        if path.is_empty() {
            return None;
        }
        let metres = std::iter::once(&from)
            .chain(&path)
            .zip(&path)
            .map(|(&a, &b)| distance(a, b))
            .sum();
        Some((metres, path))
    }
}

impl State {
    pub(super) fn group_pickup(
        &mut self,
        owner: usize,
        mut indices: Vec<usize>,
        queue: bool,
    ) -> usize {
        // Unit IDs break distance ties independently of selection order.
        indices.sort_unstable_by_key(|&i| self.units[i].id);
        let carriers: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&i| self.units[i].data().capacity > 0)
            .collect();
        let mut squads = indices;
        squads.retain(|&i| self.units[i].can_board());
        let mut accepted = 0;
        // Positions stay fixed during this command. Reuse route lengths
        // across rounds, but never across clicks or simulation ticks.
        let mut lengths = HashMap::new();
        // Give each carrier one pickup per round. Recheck seats and drawbars
        // after issuing the orders, since each Mount reserves its own place.
        while !squads.is_empty() {
            let costs: Vec<_> = carriers
                .iter()
                .map(|&j| self.pickup_distances(j, &squads, queue, &mut lengths))
                .collect();
            let pairs = nearest_pickups(&costs, squads.len());
            let before = squads.len();
            for (i, carrier) in pairs.into_iter().enumerate().rev() {
                if let Some(j) = carrier {
                    let action = Mount(self.units[carriers[j]].id);
                    accepted += self.command_units(owner, vec![squads.remove(i)], action, queue);
                }
            }
            if squads.len() == before {
                break;
            }
        }
        accepted
    }

    fn pickup_distances(
        &self,
        j: usize,
        squads: &[usize],
        queue: bool,
        lengths: &mut HashMap<(usize, usize), Option<f32>>,
    ) -> Vec<(usize, i64)> {
        let carrier = &self.units[j];
        let action = Mount(carrier.id);
        let reserved = self
            .units
            .iter()
            .filter(|u| u.mounted == Some(carrier.id) || u.orders.contains(&action))
            .count();
        let origin = carrier.firing_position(queue);
        let mut distances = Vec::new();
        for (i, &index) in squads.iter().enumerate() {
            let squad = &self.units[index];
            // Replacing a squad's own reservation doesn't take another seat.
            let others = reserved - usize::from(squad.orders.contains(&action));
            if others >= carrier.data().capacity as usize
                || queue && !squad.can_append(action)
                || !self.may_order(squad, action)
            {
                continue;
            }
            let length = lengths.entry((j, index)).or_insert_with(|| {
                carrier
                    .pickup_route(self.map(), origin, squad.firing_position(queue))
                    .map(|(metres, _)| metres)
            });
            if let Some(metres) = *length {
                distances.push((i, (metres * 1000.).round() as i64));
            }
        }
        distances
    }

    pub(super) fn request_pickup(&mut self, j: usize, owner: usize, queue: bool) {
        let carrier = &self.units[j];
        // Teammates may board, but cannot give this carrier orders. A direct
        // request may pause a route, whereas Shift preserves a moving pickup.
        if carrier.owner != owner || !carrier.can_take_waypoint() {
            return;
        }
        match carrier.orders.first() {
            None | Some(Pickup(_)) => {}
            Some(a) if !queue && a.waypoint().is_some() && carrier.orders.len() < MAX_ORDERS => {}
            _ => return,
        }
        self.assign_pickup(j);
    }

    /// Take the closest active squad first. A queued request can wait for
    /// its waypoint without preventing another squad from boarding sooner.
    pub(super) fn assign_pickup(&mut self, j: usize) {
        let carrier = &self.units[j];
        let order = Mount(carrier.id);
        let replacing = matches!(carrier.orders.first(), Some(Pickup(_)));
        let next = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                u.owner == carrier.owner && u.orders.contains(&order) && self.may_order(u, order)
            })
            .filter_map(|(i, u)| {
                let waiting = u.orders.first() != Some(&order);
                let (metres, path) =
                    carrier.pickup_route(self.map(), carrier.pos, u.firing_position(waiting))?;
                Some(((waiting, metres.to_bits(), u.id), i, path))
            })
            .min_by_key(|(priority, _, _)| *priority);
        let Some(((waiting, _, id), i, path)) = next else {
            if replacing {
                self.next_order(j);
            }
            return;
        };
        let action = Pickup(id);
        let carrier = &mut self.units[j];
        if replacing {
            carrier.orders[0] = action;
        } else {
            carrier.orders.insert(0, action);
        }
        carrier.path.clear();
        carrier.wheel_route = None;
        carrier.movement_residual = [0.; 2];
        if waiting || path.is_empty() {
            return;
        }
        // Take the fast route from opposite ends. Actual road, field and
        // crew speeds determine the meeting point, even around obstacles.
        if !carrier.can_fly() {
            self.units[i].path = path
                .iter()
                .rev()
                .skip(1)
                .copied()
                .chain([carrier.pos])
                .collect();
        }
        self.units[j].path = path;
    }

    pub(super) fn drive_pickup(&mut self, j: usize, id: u32, traffic: &Traffic) {
        let carrier = &self.units[j];
        let order = Mount(carrier.id);
        let Some(i) = self.index(id).filter(|&i| {
            self.units[i].orders.contains(&order) && self.may_order(&self.units[i], order)
        }) else {
            self.assign_pickup(j);
            return;
        };
        let squad = &self.units[i];
        if squad.orders.first() != Some(&order) {
            return;
        }
        let gap = distance(carrier.pos, squad.pos);
        // The squad walks towards us while we brake. Stop at contact
        // instead of driving at the squad's previous location until it
        // boards a truck still travelling at road speed.
        if carrier.drive_speed > 0. {
            let axis = Vec2::from_angle(carrier.drive_bearing);
            let offset = Vec2::from(squad.pos) - Vec2::from(carrier.pos);
            let seconds = carrier.drive_speed / carrier.data().braking(carrier.veterancy);
            let closing = (-Vec2::from(squad.last_step).dot(axis) / STEP).max(0.);
            let runout = (0.5 * carrier.drive_speed + closing) * seconds;
            if gap < BOARDING_RANGE
                || gap <= BOARDING_RANGE + runout
                    && offset.dot(axis) > 0.
                    && axis.perp_dot(offset).abs() < BOARDING_RANGE
            {
                let map = self.map().clone();
                let carrier = &mut self.units[j];
                carrier.wheel_route = None;
                carrier.tracked_turn = None;
                carrier.movement_residual = [0.; 2];
                carrier.brake(&map, traffic);
                return;
            }
        }
        if gap < BOARDING_RANGE {
            return;
        }
        let map = &self.map().clone();
        if carrier.path.is_empty() {
            // Leave the squad its normal retry window if routing failed.
            self.next_order(j);
            return;
        }
        let mut reverse = false;
        if carrier.can_fly()
            || gap <= carrier.data().road_mps() && map.segment_open(carrier.pos, squad.pos)
        {
            let pos = squad.pos;
            let wheeled = carrier.data().wheeled();
            if wheeled {
                let offset = Vec2::from(pos) - Vec2::from(carrier.pos);
                let nose = Vec2::from_angle(carrier.heading);
                let lateral = nose.perp_dot(offset).abs();
                // Inside either steering circle the driver would have to
                // loop away. Let the crew close the last few metres on foot.
                if gap * gap < 2. * carrier.data().min_turn_radius_m() * lateral {
                    let stop = carrier.pos;
                    let path = &mut self.units[i].path;
                    path.clear();
                    path.push(stop);
                    return;
                }
                // Back up to a nearby squad or tow hook behind the truck.
                reverse = nose.dot(offset) < 0.;
            }
            // A small change to the meeting point does not warrant
            // abandoning a steering arc already within boarding range.
            if !wheeled || distance(carrier.path[0], pos) >= BOARDING_RANGE {
                self.units[j].path.truncate(1);
                self.units[j].path[0] = pos;
            }
        }
        self.units[j].drive(map, reverse, traffic);
    }
}

/// Match as many distinct carriers and squads as possible, then minimize the
/// total distance along the carriers' planned pickup routes.
fn nearest_pickups(costs: &[Vec<(usize, i64)>], squads: usize) -> Vec<Option<usize>> {
    let mut assigned: Vec<Option<(usize, i64)>> = vec![None; squads];
    let mut pickup = vec![None; costs.len()];
    loop {
        // Find the cheapest way to add one pickup. Start at any free carrier
        // and allow an earlier pairing to be undone for its distance credit.
        // Integer millimetres keep those reverse costs exact.
        let mut pending = VecDeque::new();
        let mut cost = vec![i64::MAX; costs.len()];
        for (j, slot) in pickup.iter().enumerate() {
            if slot.is_none() {
                cost[j] = 0;
                pending.push_back((j, 0));
            }
        }
        let mut best = vec![i64::MAX; squads];
        let mut from = vec![0; squads];
        while let Some((j, start)) = pending.pop_front() {
            if start > cost[j] {
                continue;
            }
            for &(i, distance) in &costs[j] {
                let candidate = start + distance;
                if candidate >= best[i] {
                    continue;
                }
                best[i] = candidate;
                from[i] = j;
                if let Some((previous, credit)) = assigned[i] {
                    cost[previous] = candidate - credit;
                    pending.push_back((previous, cost[previous]));
                }
            }
        }
        let Some(mut i) = (0..squads)
            .filter(|&i| assigned[i].is_none() && best[i] != i64::MAX)
            .min_by_key(|&i| best[i])
        else {
            return assigned
                .into_iter()
                .map(|pair| pair.map(|(j, _)| j))
                .collect();
        };
        // Follow the alternating path back to its free carrier.
        loop {
            let j = from[i];
            assigned[i] = Some((j, best[i] - cost[j]));
            let Some(old) = pickup[j].replace(i) else {
                break;
            };
            i = old;
        }
    }
}
