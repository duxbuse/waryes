//! A hitch uses the same meeting and disembark orders as a passenger.
//! Keep the gun on its own axle and move the truck only once it is hitched.
use super::*;
use glam::Vec2;

pub(in crate::battle) const DRAWBAR: f32 = 10.5;

impl Unit {
    /// Centre-to-axle spacing in metres for an attached gun.
    pub const TOW_SPACING: f32 = DRAWBAR;

    pub fn hitched(&self) -> bool {
        self.mounted.is_some() && self.data().towed()
    }

    pub fn can_board(&self) -> bool {
        self.can_take_waypoint() && (self.on_foot() || self.data().towed())
    }

    // The barrel points away from the hitch. Follow the previous axle
    // through turns, limiting the articulation when the driver reverses.
    fn trail(&mut self, truck: Point, heading: f32, edge: f32) {
        let rear = Vec2::from_angle(heading + PI);
        let offset = Vec2::from(self.pos) - Vec2::from(truck);
        let turn = if offset.length() > DRAWBAR + 1. || offset.length() < 1. {
            0.
        } else {
            rear.angle_to(offset).clamp(-1.1, 1.1)
        };
        let axis = Vec2::from_angle(turn).rotate(rear);
        self.heading = axis.to_angle();
        let bound = Vec2::splat(edge);
        self.pos = (Vec2::from(truck) + DRAWBAR * axis)
            .clamp(-bound, bound)
            .into();
        if let Some(lock) = self.weapons.first_mut() {
            lock.bearing = None;
        }
    }
}

impl State {
    pub(in crate::battle) fn follow_carrier(&mut self, i: usize, j: usize) {
        let truck = self.units[j].pos;
        if self.units[i].hitched() {
            let heading = self.units[j].heading;
            let edge = self.map().size * 0.5;
            self.units[i].trail(truck, heading, edge);
        } else {
            self.units[i].pos = truck;
        }
    }

    pub(super) fn hitch_available(&self, gun: &Unit, carrier: &Unit) -> bool {
        !carrier.can_fly()
            && carrier.owner == gun.owner
            && !self.units.iter().any(|u| {
                u.id != gun.id
                    && u.data().towed()
                    && (u.mounted == Some(carrier.id) || u.orders.contains(&Mount(carrier.id)))
            })
    }

    // Shift preserves earlier orders, including an explicitly chosen hitch.
    // A direct fast move can also redirect a pickup already in progress.
    pub(super) fn reserve_tow(&mut self, i: usize, queue: bool) -> Option<u32> {
        let gun = &self.units[i];
        if queue {
            if let Some(&Mount(id)) = gun.orders.last() {
                return Some(id);
            }
            if gun.orders.len() + 2 > MAX_ORDERS {
                return None;
            }
        }
        let id = match gun.orders.first() {
            Some(&Mount(id)) => id,
            _ => gun.last_tow?,
        };
        let truck = &self.units[self.index(id)?];
        if !(truck.orders.is_empty() || truck.orders.first() == Some(&Pickup(gun.id)))
            || !truck.can_take_waypoint()
            || self.passengers(id) != 0
            || !self.may_order(gun, Mount(id))
        {
            return None;
        }
        self.command_units(gun.owner, vec![i], Mount(id), queue);
        Some(id)
    }

    pub(super) fn finish_pickup(&mut self, i: usize, j: usize, paired: bool) {
        let id = self.units[j].id;
        self.units[i].mounted = Some(id);
        self.units[i].pos = self.units[j].pos;
        if paired
            && self.units[i].hitched()
            && let Some(&Fast(p)) = self.units[i].orders.get(1)
        {
            // Transfer the destination only on a successful hitch. Cancelling
            // the volley/meeting cannot leave an empty truck driving away.
            let follow_up = self.units[i].orders.split_off(2);
            self.units[i].stop();
            self.units[i].orders = follow_up;
            self.units[j].orders[0] = UnloadAt(p);
            self.units[j].path.clear();
            self.plan(j);
            return;
        }
        if paired {
            self.assign_pickup(j);
        }
        self.next_order(i);
    }
}
