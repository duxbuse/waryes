use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pickup {
    pub owner: usize,
    pub carrier: u32,
    pub squad: u32,
    pub dest: Point,
}

impl State {
    pub(super) fn drop_passengers(&mut self, i: usize, at: Option<usize>, contact: bool) -> bool {
        let u = &self.units[i];
        let (owner, carrier) = (u.owner, u.id);
        let dest = u.path.last().copied();
        let arrived = at.is_some_and(|j| {
            let z = &self.map().zones[j];
            dest.is_none_or(|p| inside(p, z.pos, z.size))
        });
        // A flag can be several kilometres across. On a quiet approach,
        // finish the trip to the selected cover or escort position.
        if !contact && (!arrived || dest.is_some_and(|p| distance(u.pos, p) > 150.)) {
            return false;
        }
        // Ordinary CPU deployments pair a single squad with its own carrier.
        let pickup = dest.filter(|_| !arrived).and_then(|dest| {
            let squad = self
                .units
                .iter()
                .find(|s| s.owner == owner && s.mounted == Some(carrier))?;
            Some(Pickup {
                owner,
                carrier,
                squad: squad.id,
                dest,
            })
        });
        if !self.command(owner, &[carrier], Action::Unload, false) {
            return false;
        }
        if let Some(pair) = pickup {
            self.bot_memory.pickups.push(pair);
        }
        true
    }

    pub(super) fn resume_transports(&mut self, owner: usize, close: &impl Fn(Point) -> bool) {
        let mut waiting = std::mem::take(&mut self.bot_memory.pickups);
        waiting.retain(|p| {
            if p.owner != owner {
                return true;
            }
            let (Some(c), Some(s)) = (self.index(p.carrier), self.index(p.squad)) else {
                return false;
            };
            let (carrier, squad) = (&self.units[c], &self.units[s]);
            if carrier.owner != owner
                || squad.owner != owner
                || carrier.routing
                || squad.routing
                || !carrier.present()
                || !squad.alive()
                || carrier.returning
                || squad.building.is_some()
                || distance(carrier.pos, squad.pos) > 50.
            {
                return false;
            }
            if squad.mounted == Some(p.carrier) {
                // Do not issue another unload in the same decision.
                if close(carrier.pos) {
                    return true;
                }
                self.command(owner, &[p.carrier], Action::Fast(p.dest), false);
                return false;
            }
            if squad.mounted.is_some() {
                return false;
            }
            let mounting = Action::Mount(p.carrier);
            if close(carrier.pos) || close(squad.pos) {
                if squad.orders.first() == Some(&mounting) {
                    self.command(owner, &[p.squad], Action::Stop, false);
                }
                return true;
            }
            squad.orders.first() == Some(&mounting)
                || self.command(owner, &[p.squad], mounting, false)
        });
        self.bot_memory.pickups = waiting;
    }
}
