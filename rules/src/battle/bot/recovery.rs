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
        let empty = unit.limited_ammo() && u.ammo.iter().all(|&n| n == 0);
        let low = unit.limited_ammo()
            && unit
                .weapons
                .iter()
                .zip(&u.ammo)
                .any(|(w, &n)| n * 5 <= w.ammo);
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
            if u.suppression > 30. || u.morale < 45. {
                return true;
            }
            self.paused.retain(|&v| v != id);
        } else if !self.urgent() && u.suppression >= 75. && u.building.is_none() {
            self.paused.push(id);
            s.command(owner, &[id], Action::Stop, false);
            return true;
        }
        false
    }
}
