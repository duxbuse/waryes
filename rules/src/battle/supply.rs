//! Service is settled in unit order. Debit each source immediately so two
//! recipients can never spend the same points on the same tick.
use super::*;

const REPAIR_COST: u32 = 10;
const COUNTERMEASURE_COST: u32 = 10;

impl Unit {
    /// Return (source, recipient) for either direction of a friendly right-click.
    /// Mobile stock can only be transferred from a base.
    pub fn supply_pair<'a>(&'a self, target: &'a Unit) -> Option<(&'a Unit, &'a Unit)> {
        if self.id == target.id
            || self.team != target.team
            || !self.can_take_waypoint()
            || self.plane()
            || self.train()
            || !target.present()
            || target.plane()
            || target.train()
            || target.building.is_some()
            || target.returning
            || target.routing
        {
            return None;
        }
        if target.data().id == "support_fob"
            || target.data().mobile_supply() && !self.data().mobile_supply()
        {
            Some((target, self))
        } else if self.data().mobile_supply() && target.data().supply_capacity == 0 {
            Some((self, target))
        } else {
            None
        }
    }

    /// A queued departure waits through each affordable repair or reload.
    pub(super) fn can_service(&self, recipient: &Unit) -> bool {
        let stock = self.supply_points;
        (stock > 0
            && self.data().id == "support_fob"
            && recipient.data().mobile_supply()
            && recipient.supply_points < recipient.data().supply_capacity)
            || (stock >= COUNTERMEASURE_COST
                && self.data().mobile_supply()
                && !self.can_fly()
                && (recipient.smoke_spent || recipient.flares_spent))
            || (stock >= REPAIR_COST && recipient.hp < recipient.data().hp)
            || recipient
                .ammo
                .iter()
                .zip(&recipient.data().weapons)
                .any(|(&n, w)| n < w.ammo && stock >= w.supply_cost)
    }

    pub(super) fn at_supply_gate(&self, map: &maps::Map) -> bool {
        map.entries[self.team]
            .iter()
            .any(|&p| distance(self.pos, p) <= map.size * 0.008)
    }

    fn stopped_for_service(&self) -> bool {
        self.present()
            && self.hover_station.is_none()
            && (self.orders.is_empty()
                || matches!(
                    self.orders.first(),
                    Some(Action::Resupply(_) | Action::Refilling { .. })
                ) && self.path.is_empty())
            && !self.routing
            && !self.returning
            && self.building.is_none()
    }

    /// Shared by the simulation and the friendly supply overlay.
    pub fn active_supply_radius(&self) -> Option<f32> {
        (self.supply_points > 0 && self.stopped_for_service()).then(|| self.data().supply_radius())
    }

    fn needs_service(&self) -> bool {
        self.hp < self.data().hp
            || self
                .ammo
                .iter()
                .zip(&self.data().weapons)
                .any(|(&n, w)| n < w.ammo)
    }

    pub(super) fn repair_and_rearm(&mut self, mut budget: u32) -> u32 {
        let initial = budget;
        let data = self.data();
        for (n, w) in self.ammo.iter_mut().zip(&data.weapons) {
            let missing = w.ammo - *n;
            let rounds = missing.min(budget.checked_div(w.supply_cost).unwrap_or(missing));
            *n += rounds;
            budget -= rounds * w.supply_cost;
        }
        if self.hp < data.hp && budget >= REPAIR_COST {
            self.hp = (self.hp + data.hp * 0.1).min(data.hp);
            budget -= REPAIR_COST;
        }
        initial - budget
    }
}

impl State {
    // An empty vehicle can queue a delivery behind its visit to a stocked FOB.
    pub(super) fn plans_refill(&self, u: &Unit) -> bool {
        u.orders.iter().any(|order| {
            if matches!(order, Action::Refill | Action::Refilling { .. }) {
                return self.nearest_fob(u).is_some();
            }
            let Action::Resupply(id) = *order else {
                return false;
            };
            self.index(id).is_some_and(|i| {
                let base = &self.units[i];
                base.data().id == "support_fob" && base.active_supply_radius().is_some()
            })
        })
    }

    pub(super) fn nearest_fob(&self, u: &Unit) -> Option<usize> {
        self.units
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.team == u.team
                    && b.data().id == "support_fob"
                    && b.active_supply_radius().is_some()
            })
            .min_by_key(|(_, b)| (distance(u.pos, b.pos).to_bits(), b.id))
            .map(|(i, _)| i)
    }

    // Keep the round trip in one queue slot. If a base runs dry while
    // travelling or only provides a partial load, keep the original post.
    pub(super) fn refill_leg(&self, u: &Unit, home: Point) -> Action {
        if u.supply_points < u.data().supply_capacity
            && let Some(j) = self.nearest_fob(u)
        {
            Action::Refilling {
                fob: self.units[j].id,
                home,
            }
        } else {
            Action::Move(home)
        }
    }

    fn refill_vehicle(&mut self, i: usize) {
        let u = &self.units[i];
        let capacity = u.data().supply_capacity;
        if !u.data().mobile_supply() || u.supply_points == capacity {
            return;
        }
        let Some(base) = self.nearest_fob(u).filter(|&j| {
            distance(u.pos, self.units[j].pos) <= self.units[j].data().supply_radius()
        }) else {
            self.units[i].refill_ticks = 0;
            return;
        };
        self.units[i].refill_ticks += 1;
        if self.units[i].refill_ticks >= SUPPLY_SERVICE_TICKS {
            let transfer =
                (capacity - self.units[i].supply_points).min(self.units[base].supply_points);
            self.units[base].supply_points -= transfer;
            self.units[i].supply_points += transfer;
            self.units[i].refill_ticks = 0;
        }
    }

    pub(super) fn service_units(&mut self) {
        let map = &self.map().clone();
        let sources: Vec<_> = self
            .units
            .iter()
            .enumerate()
            .filter_map(|(i, u)| u.active_supply_radius().map(|r| (i, r)))
            .collect();
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            if !u.stopped_for_service() || u.plane() || u.train() {
                u.supply = 0;
                u.smoke_service = 0;
                u.refill_ticks = 0;
                continue;
            }
            self.refill_vehicle(i);
            let u = &self.units[i];
            let needs_service = u.needs_service();
            if !needs_service && !u.smoke_spent && !u.flares_spent {
                self.units[i].supply = 0;
                self.units[i].smoke_service = 0;
                continue;
            }
            let at_gate = u.at_supply_gate(map);
            let nearby = sources.iter().filter_map(|&(j, r)| {
                let source = &self.units[j];
                (i != j
                    && source.team == u.team
                    && source.supply_points > 0
                    && distance(source.pos, u.pos) <= r)
                    .then_some(j)
            });
            // Aircraft carry flares in place of grenade or hull smoke.
            let truck = nearby.clone().find(|&j| {
                let source = &self.units[j];
                source.data().mobile_supply()
                    && !source.can_fly()
                    && source.supply_points >= COUNTERMEASURE_COST
            });
            let source = nearby.max_by_key(|&j| self.units[j].supply_points);
            if (u.smoke_spent || u.flares_spent)
                && let Some(j) = truck
            {
                self.units[i].smoke_service += 1;
                if self.units[i].smoke_service >= SUPPLY_SERVICE_TICKS {
                    self.units[j].supply_points -= COUNTERMEASURE_COST;
                    self.units[i].smoke_spent = false;
                    self.units[i].flares_spent = false;
                    self.units[i].smoke_service = 0;
                }
            } else {
                self.units[i].smoke_service = 0;
            }
            if !needs_service || (!at_gate && source.is_none()) {
                self.units[i].supply = 0;
                continue;
            }
            self.units[i].supply += 1;
            if self.units[i].supply >= SUPPLY_SERVICE_TICKS {
                self.units[i].supply -= HZ;
                if at_gate {
                    self.units[i].repair_and_rearm(u32::MAX);
                } else if let Some(j) = source {
                    let budget = self.units[j].supply_points;
                    let spent = self.units[i].repair_and_rearm(budget);
                    self.units[j].supply_points -= spent;
                }
            }
        }
    }
}
