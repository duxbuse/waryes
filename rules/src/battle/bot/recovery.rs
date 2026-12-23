use super::*;

impl Plan {
    pub fn maintain(&mut self, s: &mut State, i: usize, under_pressure: bool) -> bool {
        let u = &s.units[i];
        let unit = u.data();
        if u.plane() || unit.commander || (unit.capacity > 0 && s.passengers(u.id) > 0) {
            return false;
        }
        let (owner, id) = (u.owner, u.id);
        let gate = s.nearest_entry(u.team, u.pos);
        let trip = distance(u.pos, gate);
        let at_gate = trip <= s.map().size * 0.008;
        let service = self.recovering.contains(&id);
        let mut reserves = unit
            .weapons
            .iter()
            .zip(&u.ammo)
            .filter(|(w, _)| w.needs_supply(unit));
        let low = reserves.any(|(w, &n)| n * 5 <= w.ammo);
        // A sidearm doesn't make an empty mortar useful on the line.
        let empty = low
            && (u.ammo.iter().all(|&n| n == 0)
                || u.can_counter_battery() && u.ammo.first() == Some(&0));
        let threshold = 0.25 + 0.05 * u.veterancy as f32 + if unit.cost >= 150 { 0.1 } else { 0. };
        let damaged = u.hp < unit.hp * threshold;
        let time_left = s.duration().saturating_sub(s.tick) as f32 / HZ as f32;
        let practical = travel::field_seconds(unit, 2. * trip) + 15. < time_left;
        if service && at_gate && u.hp >= unit.hp && !low {
            self.recovering.retain(|&v| v != id);
            self.report.recovered += 1;
            return false;
        }
        if empty
            || service
            || (s.tick > 0
                && practical
                && !self.urgent()
                && (damaged || (low && !under_pressure))
                && (u.building.is_none() || !under_pressure))
        {
            if !service {
                self.recovering.push(id);
                self.report.repairs += 1;
            }
            let action = if u.building.is_some() {
                Action::Ungarrison
            } else if at_gate {
                Action::Stop
            } else {
                Action::Fast(gate)
            };
            if u.orders.first() != Some(&action)
                && !(at_gate && u.orders.is_empty() && u.building.is_none())
            {
                s.command(owner, &[id], action, false);
            }
            return true;
        }
        if self.paused.contains(&id) {
            if u.morale < 45. {
                return true;
            }
            self.paused.retain(|&v| v != id);
        } else if !self.urgent() && u.suppressed() && u.building.is_none() {
            self.paused.push(id);
            s.command(owner, &[id], Action::Stop, false);
            return true;
        }
        false
    }
}

impl Unit {
    fn needs_shells(&self, owner: usize) -> bool {
        self.owner == owner
            && self.present()
            && !self.routing
            && !self.returning
            && self.can_counter_battery()
            && self
                .ammo
                .first()
                .is_some_and(|&n| n * 2 <= self.data().weapons[0].ammo)
    }
}

impl State {
    fn incoming_supply_vehicle(&self, owner: usize) -> bool {
        let deck = self.account(owner).0;
        self.inbound()
            .any(|d| d.owner == owner && catalog().units[deck.cards[d.card].unit].mobile_supply())
    }

    // Request a real card before the battery runs dry. Never spend
    // credits reserved for the last commander's replacement.
    pub(super) fn request_supply_vehicle(&mut self, owner: usize, plan: &mut Plan) {
        let Some(gun) = self.units.iter().find(|u| u.needs_shells(owner)) else {
            return;
        };
        if self.incoming_supply_vehicle(owner)
            || self.units.iter().any(|u| {
                u.owner == owner
                    && u.can_take_waypoint()
                    && u.data().mobile_supply()
                    && (u.supply_points >= gun.data().weapons[0].supply_cost
                        || self.nearest_fob(u).is_some())
            })
        {
            return;
        }
        let (deck, credit, stock) = self.account(owner);
        let Some(card) = deck.cards.iter().enumerate().position(|(i, c)| {
            stock[i] > 0 && c.cost() <= credit && catalog().units[c.unit].mobile_supply()
        }) else {
            return;
        };
        if !self
            .units
            .iter()
            .any(|u| u.owner == owner && u.alive() && u.data().commander)
            && let Some(cmd) = command_card(deck, stock, Preference::Ground, credit)
            && credit < deck.cards[card].cost() + deck.cards[cmd].cost()
        {
            return;
        }
        if let Some((purchase, _)) =
            self.purchase_route(owner, card, gun.firing_position(true), Travel::Fast, &[])
        {
            self.order_purchase(owner, purchase, plan);
        }
    }

    // Stop on entering the service area, without routing through the other unit.
    fn approach_supply_site(&mut self, i: usize, site: Point, radius: f32) -> bool {
        let u = &self.units[i];
        if distance(site, u.pos) <= radius {
            if !u.orders.is_empty() {
                self.command(u.owner, &[u.id], Action::Stop, false);
            }
            return true;
        }
        if distance(u.firing_position(true), site) <= radius {
            return true;
        }
        let goal = glam::Vec2::from(site)
            .move_towards(u.pos.into(), radius * 0.6)
            .to_array();
        let goal = if self.map().walkable(goal) {
            goal
        } else {
            site
        };
        self.command(u.owner, &[u.id], Action::Fast(goal), false)
    }

    // A vehicle serves one dispersed firing position at a time. Reserve crews
    // waiting for supplies so they don't race the vehicle back to the gate.
    pub(super) fn supply_batteries(&mut self, owner: usize) -> Vec<u32> {
        let mut assigned = Vec::new();
        let mut waiting = Vec::new();
        let inbound = self.incoming_supply_vehicle(owner);
        let mut available = 0;
        for i in 0..self.units.len() {
            let carrier = &self.units[i];
            if carrier.owner != owner
                || !carrier.data().mobile_supply()
                || !carrier.can_take_waypoint()
            {
                continue;
            }
            let radius = carrier.data().supply_radius();
            let gun = self
                .units
                .iter()
                .filter(|gun| {
                    gun.needs_shells(owner) && gun.orders.is_empty() && !assigned.contains(&gun.id)
                })
                .min_by_key(|gun| {
                    let d = distance(gun.pos, carrier.pos);
                    (d > radius, gun.ammo[0] > 0, d.to_bits(), gun.id)
                });
            let cost = gun.map_or(1, |g| g.data().weapons[0].supply_cost);
            if carrier.supply_points < cost
                && let Some(j) = self.nearest_fob(carrier)
            {
                let base = &self.units[j];
                available = available.max(carrier.supply_points + base.supply_points);
                self.approach_supply_site(i, base.pos, base.data().supply_radius());
                continue;
            }
            available = available.max(carrier.supply_points);
            let Some(gun) = gun.filter(|_| carrier.supply_points >= cost) else {
                continue;
            };
            let id = gun.id;
            if distance(gun.pos, carrier.pos) <= radius {
                waiting.push(id);
            }
            if self.approach_supply_site(i, gun.pos, radius) {
                assigned.push(id);
            }
        }
        // Crews above the low-ammo threshold may still engage during the trip.
        for gun in &self.units {
            if gun.needs_shells(owner)
                && gun.orders.is_empty()
                && gun.ammo[0] * 5 <= gun.data().weapons[0].ammo
                && (inbound || available >= gun.data().weapons[0].supply_cost)
                && !waiting.contains(&gun.id)
            {
                waiting.push(gun.id);
            }
        }
        waiting
    }
}
