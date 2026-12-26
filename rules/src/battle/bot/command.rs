use super::*;

// A flyer can rotate between objectives. Ground-only decks need another
// independent lane to reach the centre while taking the two nearer flags.
pub(super) fn commander_limit(deck: &Deck) -> usize {
    if deck.cards.iter().any(|c| {
        catalog().units[c.unit].commander
            && catalog().units[c.transport.unwrap_or(c.unit)].helicopter
    }) {
        2
    } else {
        3
    }
}

pub(super) enum Preference {
    Flying,
    Ground,
    TransportedSquad,
}

// Preferences are soft so custom decks can fill several positions from
// one card, or fall back to a different commander when stock runs out.
pub(super) fn command_card(
    deck: &Deck,
    stock: &[u32],
    preference: Preference,
    budget: u32,
) -> Option<usize> {
    deck.cards
        .iter()
        .enumerate()
        .filter(|(i, c)| stock[*i] > 0 && catalog().units[c.unit].commander)
        .min_by_key(|(_, c)| {
            let mover = &catalog().units[c.transport.unwrap_or(c.unit)];
            (
                c.cost() > budget,
                match preference {
                    Preference::Flying => !mover.helicopter,
                    Preference::Ground => mover.helicopter,
                    Preference::TransportedSquad => c.transport.is_none(),
                },
                c.cost(),
                std::cmp::Reverse(mover.road as u32),
            )
        })
        .map(|(i, _)| i)
}

impl State {
    // Reconstruct reservations from friendly orders on every decision. A loss
    // or a change of destination automatically frees the previous objective.
    pub(super) fn command_targets(&self, team: usize) -> Vec<Option<u32>> {
        let map = self.map();
        let mut assigned = vec![None; map.zones.len()];
        let zone_at = |p| map.zones.iter().position(|z| inside(p, z.pos, z.size));
        for d in self.inbound() {
            if d.team == team
                && catalog().units[self.account(d.owner).0.cards[d.card].unit].commander
                && let Some(j) = zone_at(d.pos)
            {
                assigned[j] = Some(0); // Unit IDs start at one.
            }
        }
        for u in &self.units {
            if u.team != team || !u.data().commander || !u.alive() || u.routing {
                continue;
            }
            let mover = u
                .mounted
                .and_then(|id| self.index(id))
                .map_or(u, |i| &self.units[i]);
            if let Some(&dest) = mover.path.last() {
                if let Some(j) = zone_at(dest) {
                    assigned[j].get_or_insert(mover.id);
                }
            } else if let Some(j) = map
                .zones
                .iter()
                .position(|z| inside(mover.pos, self.zone_position(z.pos), z.size))
            {
                assigned[j] = Some(mover.id);
            }
        }
        assigned
    }

    fn next_flag(
        &self,
        team: usize,
        pos: Point,
        assigned: &[Option<u32>],
        plan: &Plan,
    ) -> Option<usize> {
        // Commit one commander at a time, including queued replacements.
        if plan.pressing() {
            return plan.focus.filter(|&j| assigned[j].is_none());
        }
        let map = self.map();
        (0..self.zones.len())
            .filter(|&j| self.zones[j].owner != Some(team) && assigned[j].is_none())
            .min_by(|&a, &b| {
                distance(pos, map.zones[a].pos).total_cmp(&distance(pos, map.zones[b].pos))
            })
    }

    // Only count flags that are currently paying points.
    pub(super) fn holds_majority(&self, team: usize) -> bool {
        let flags = &self.map().zones;
        let total: u32 = flags.iter().map(|z| z.points).sum();
        let held: u32 = flags
            .iter()
            .zip(&self.zones)
            .filter(|(_, c)| c.owner == Some(team) && !c.contested && c.capturing.is_none())
            .map(|(z, _)| z.points)
            .sum();
        held * 2 > total
    }

    pub(super) fn direct_commander(
        &mut self,
        i: usize,
        at: Option<usize>,
        loaded: bool,
        assigned: &mut [Option<u32>],
        plan: &Plan,
        risks: &[Contact],
    ) -> bool {
        let u = &self.units[i];
        let (owner, team, id) = (u.owner, u.team, u.id);
        let card = self.account(owner).0.cards[u.card];
        if !catalog().units[card.unit].commander {
            return false;
        }
        let map = &self.map().clone();
        if !u.data().commander && !loaded {
            // Keep the carrier beside its dismounted squad for the next leg.
            return self.units.iter().any(|v| {
                v.owner == owner
                    && v.card == u.card
                    && v.present()
                    && v.data().commander
                    && distance(v.pos, u.pos) < 30.
            });
        }
        if matches!(u.orders.first(), Some(Action::Mount(_))) {
            return true;
        }
        if let Some(j) = at
            && (self.zones[j].owner != Some(team) || self.zones[j].contested)
            && assigned[j].is_none_or(|v| v == id)
            && (!u.can_fly() || map.walkable(u.pos))
        {
            assigned[j] = Some(id);
            if loaded {
                self.command(owner, &[id], Action::Unload, false);
                assigned[j] = None; // The squad takes over the reservation below.
            } else if !u.orders.is_empty() {
                self.command(owner, &[id], Action::Stop, false);
            }
            return true;
        }
        if plan
            .centre
            .as_ref()
            .is_some_and(|c| c.flight(self, i, assigned, risks))
        {
            return true;
        }
        let u = &self.units[i];
        if u.path.last().is_some_and(|&p| {
            map.zones.iter().enumerate().any(|(j, z)| {
                assigned[j] == Some(id)
                    && self.zones[j].owner != Some(team)
                    && inside(p, z.pos, z.size)
            })
        }) {
            return true;
        }
        if u.orders.is_empty()
            && at.is_some_and(|j| self.zones[j].owner == Some(team) && map.zones[j].points > 1)
            && !plan.urgent()
            && !plan.pressing()
            && self.holds_majority(team)
        {
            return true;
        }
        if plan.defending()
            && at.is_some_and(|j| self.zones[j].owner == Some(team))
            && plan
                .focus
                .is_none_or(|j| self.zones[j].capturing != Some(1 - team) || assigned[j].is_some())
        {
            return true;
        }
        let focus = plan.focus.filter(|&j| {
            assigned[j].is_none()
                && (plan.urgent()
                    || self.zones[j].capturing == Some(1 - team)
                    || plan.report.phase == strategy::PhasePlan::Counterattack
                        && self.zones[j].owner == Some(1 - team))
        });
        if let Some(j) = focus.or_else(|| self.next_flag(team, u.pos, assigned, plan)) {
            if u.on_foot()
                && let Some(carrier) = self.units.iter().find(|v| {
                    v.owner == owner
                        && v.card == u.card
                        && Some(v.kind) == card.transport
                        && v.present()
                        && !v.routing
                        && !v.returning
                        && distance(v.pos, u.pos) < 30.
                        && self.passengers(v.id) == 0
                })
            {
                self.command(owner, &[id], Action::Mount(carrier.id), false);
            } else if self.command(owner, &[id], Action::Fast(map.zones[j].objective), false) {
                assigned[j] = Some(id);
            }
        } else if !u.orders.is_empty() {
            self.command(owner, &[id], Action::Stop, false);
        }
        true
    }

    // Count the squad once, including while mounted or still in the entry queue.
    pub(super) fn replace_commander(
        &mut self,
        owner: usize,
        gate: Point,
        assigned: &[Option<u32>],
        plan: &mut Plan,
    ) -> bool {
        let (deck, credit, stock) = self.account(owner);
        let mut active = 0;
        let mut flying = false;
        for u in &self.units {
            if u.owner == owner && u.data().commander && u.alive() {
                active += 1;
                flying |= u.can_fly()
                    || u.mounted
                        .and_then(|id| self.index(id))
                        .is_some_and(|i| self.units[i].can_fly());
            }
        }
        for d in self.inbound().filter(|d| d.owner == owner) {
            let c = deck.cards[d.card];
            if catalog().units[c.unit].commander {
                active += 1;
                flying |= catalog().units[c.transport.unwrap_or(c.unit)].helicopter;
            }
        }
        let preference = if flying {
            Preference::Ground
        } else {
            Preference::Flying
        };
        if active < commander_limit(deck)
            && let Some(j) = self.next_flag(self.side(owner), gate, assigned, plan)
            && let Some(card) = command_card(deck, stock, preference, credit)
        {
            if credit < deck.cards[card].cost() {
                return false;
            }
            let pos = self.map().zones[j].objective;
            let stations = plan.rail_stations(self, owner);
            if let Some((purchase, _)) =
                self.purchase_route(owner, card, pos, Travel::Fast, &stations)
            {
                self.order_purchase(owner, purchase, plan);
            }
        }
        true
    }
}
