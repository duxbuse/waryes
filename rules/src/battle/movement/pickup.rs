//! A single Mount request can put both units in motion. Each participant
//! moves on its own turn, using the usual speed, terrain and traffic checks.
use super::*;

impl State {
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
                u.owner == carrier.owner
                    && u.orders.last() == Some(&order)
                    && self.may_order(u, order)
            })
            .min_by_key(|(_, u)| {
                (
                    u.orders.first() != Some(&order),
                    distance(u.pos, carrier.pos).to_bits(),
                    u.id,
                )
            });
        let Some((i, squad)) = next else {
            if replacing {
                self.next_order(j);
            }
            return;
        };
        let action = Pickup(squad.id);
        let carrier = &mut self.units[j];
        if replacing {
            carrier.orders[0] = action;
        } else {
            carrier.orders.insert(0, action);
        }
        carrier.path.clear();
        carrier.movement_residual = [0.; 2];
        self.plan_pickup(j, i);
    }

    fn plan_pickup(&mut self, j: usize, i: usize) {
        let (carrier, squad) = (&self.units[j], &self.units[i]);
        if squad.orders.first() != Some(&Mount(carrier.id))
            || distance(squad.pos, carrier.pos) < BOARDING_RANGE
        {
            return;
        }
        // Take the fast route from opposite ends. Actual road, field and
        // crew speeds determine the meeting point, even around obstacles.
        let path = carrier.route_to(self.map(), squad.pos);
        if !carrier.can_fly() && !path.is_empty() {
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
            self.units[i].orders.last() == Some(&order) && self.may_order(&self.units[i], order)
        }) else {
            self.assign_pickup(j);
            return;
        };
        let squad = &self.units[i];
        if squad.orders.first() != Some(&order) {
            return;
        }
        let gap = distance(carrier.pos, squad.pos);
        if gap < BOARDING_RANGE {
            return;
        }
        let map = self.map();
        if carrier.path.is_empty() {
            // Leave the squad its normal retry window if routing failed.
            self.next_order(j);
            return;
        }
        if carrier.can_fly()
            || gap <= carrier.data().road_mps() && map.segment_open(carrier.pos, squad.pos)
        {
            // Traffic can push the pair onto different tracks. Steer to
            // the live squad through the last second of the approach.
            let pos = squad.pos;
            self.units[j].path.truncate(1);
            self.units[j].path[0] = pos;
        }
        self.units[j].drive(map, false, traffic);
    }
}
