use super::*;
use crate::DEPLOYMENT_FRONT as FRONT;
use std::collections::VecDeque;
const DELAY: u32 = 3 * HZ;

impl State {
    pub(super) fn reset_deployment(&mut self, owner: usize) {
        let stock = self
            .account(owner)
            .0
            .cards
            .iter()
            .map(|c| c.quantity)
            .collect();
        if owner < 2 {
            self.credits[owner] = START_CREDITS;
            self.remaining[owner] = stock;
        } else {
            let extra = &mut self.cpu[owner - 2];
            extra.credits = START_CREDITS;
            extra.remaining = stock;
        }
        self.units.retain(|u| u.owner != owner);
        self.hangar.retain(|a| a.owner != owner);
    }

    pub(super) fn refund_card(&mut self, owner: usize, card: usize) {
        let price = self.account(owner).0.cards[card].cost();
        if owner < 2 {
            self.credits[owner] += price;
            self.remaining[owner][card] += 1;
        } else {
            self.cpu[owner - 2].credits += price;
            self.cpu[owner - 2].remaining[card] += 1;
        }
    }

    /// Each deployed card has one unmounted root. Buying a transport pair
    /// consumes one card, so refund the carrier and remove its passengers.
    pub(super) fn refund_deployment(&mut self, owner: usize, indices: &[usize]) -> bool {
        if indices.iter().any(|&i| self.units[i].mounted.is_some()) {
            return false;
        }
        let ids = indices
            .iter()
            .map(|&i| self.units[i].id)
            .collect::<Vec<_>>();
        for &i in indices {
            let card = self.units[i].card;
            self.refund_card(owner, card);
        }
        self.units
            .retain(|u| !ids.contains(&u.mounted.unwrap_or(u.id)));
        for unit in &mut self.units {
            if matches!(unit.orders.first(), Some(Action::Mount(id)) if ids.contains(id)) {
                unit.stop();
            }
        }
        true
    }

    pub fn deployment_edge(&self, owner: usize, card: usize) -> f32 {
        if owner >= self.cpu.len() + 2 {
            return 0.;
        }
        let team = self.side(owner);
        let range = self
            .account(owner)
            .0
            .cards
            .get(card)
            .map_or(0., |c| catalog().units[c.unit].forward);
        sign(team) * (self.map().size * FRONT - range).max(0.)
    }

    pub fn deployable(&self, owner: usize, card: usize, pos: Point) -> bool {
        if owner >= self.cpu.len() + 2 {
            return false;
        }
        let team = self.side(owner);
        let map = self.map();
        card < self.account(owner).0.cards.len()
            && map.walkable(pos)
            && sign(team) * (pos[0] - self.deployment_edge(owner, card)) >= 0.
            && (sign(team) * pos[0] >= map.size * FRONT
                || !map.zones.iter().any(|z| inside(pos, z.pos, z.size)))
    }

    // Rotate roles after inserting the built-in opening. Repeated ranks and transports keep independent card stock.
    fn opening(&self, owner: usize) -> Vec<usize> {
        let (deck, credits, remaining) = self.account(owner);
        let mut roles = VecDeque::from([
            "INF", "TNK", "REC", "INF", "AA", "TNK", "INF", "ART", "HEL", "AIR",
        ]);
        let mut stock = remaining.to_vec();
        let mut free_slots = self.free_air_slots(owner).len();
        let mut budget = credits.min(START_CREDITS - INCOME / 2);
        let mut cards = (0..deck.cards.len())
            .filter(|&i| stock[i] > 0)
            .collect::<Vec<_>>();
        let mut opening = Vec::new();
        let role = |i: usize| catalog().units[deck.cards[i].unit].slot_category();
        let commander = cards
            .iter()
            .copied()
            .find(|&i| catalog().units[deck.cards[i].unit].commander);
        let mut core = deck.opening_cards().iter().copied().chain(commander);
        while !cards.is_empty() && opening.len() < 55 {
            let slot = if let Some(index) = core.next() {
                let Some(slot) = cards
                    .iter()
                    .position(|&i| i == index && deck.cards[i].cost() <= budget)
                else {
                    continue;
                };
                if let Some(j) = roles.iter().position(|r| *r == role(index)) {
                    let r = roles.remove(j).unwrap();
                    roles.push_back(r);
                }
                slot
            } else if let Some(r) = roles.pop_front() {
                let Some(slot) = cards
                    .iter()
                    .position(|&i| role(i) == r && deck.cards[i].cost() <= budget)
                else {
                    continue;
                };
                roles.push_back(r);
                slot
            } else {
                break;
            };
            let i = cards.remove(slot);
            if role(i) == "AIR" {
                if free_slots == 0 {
                    continue;
                }
                free_slots -= 1;
            }
            budget -= deck.cards[i].cost();
            opening.push(i);
            stock[i] -= 1;
            if stock[i] > 0 {
                cards.push(i);
            }
        }
        opening
    }

    pub(super) fn deploy_starter(&mut self, owner: usize) -> bool {
        let team = self.side(owner);
        let lane = if owner < 2 {
            0.
        } else {
            let n = self.cpu[..owner - 2]
                .iter()
                .filter(|c| c.team == team)
                .count();
            [0.02, -0.02, 0.04, -0.04][n]
        };
        let indices = self.opening(owner);
        let width = self.map().size;
        let mut batch = Vec::new();
        for index in indices {
            let mut site = None;
            let edge = self.deployment_edge(owner, index);
            let base = sign(team) * width * FRONT;
            'spot: for row in [1., 2., 3., 4., 5.] {
                for col in [0., -1., 1., -2., 2., -3., 3., -4., 4., -5., 5.] {
                    let z = col * width / 12. + lane * width;
                    let x = base + sign(team) * row * width * (0.5 - FRONT) / 6.;
                    for fraction in [1., 0.75, 0.5, 0.25, 0.] {
                        let point = [
                            if fraction == 0. || base == edge {
                                x
                            } else {
                                base + (edge - base) * fraction
                            },
                            z,
                        ];
                        if self.deployable(owner, index, point)
                            && !batch.iter().any(|&(_, p)| distance(point, p) < 12.)
                            && !self
                                .units
                                .iter()
                                .any(|u| u.team == team && distance(point, u.pos) < 12.)
                        {
                            site = Some(point);
                            break 'spot;
                        }
                    }
                }
            }
            if let Some(point) = site {
                batch.push((index, point));
            }
        }
        self.purchase(owner, &batch)
    }

    pub(super) fn nearest_entry(&self, team: usize, dest: Point) -> Point {
        self.map().entries[team][self.nearest_gate(team, dest)]
    }

    pub(super) fn nearest_gate(&self, team: usize, dest: Point) -> usize {
        self.map().entries[team]
            .iter()
            .enumerate()
            .min_by(|&(_, a), &(_, b)| distance(*a, dest).total_cmp(&distance(*b, dest)))
            .unwrap()
            .0
    }

    pub(super) fn purchase(&mut self, owner: usize, batch: &[(usize, Point)]) -> bool {
        let orders = batch
            .iter()
            .map(|&(card, pos)| Reinforcement {
                card,
                pos,
                gate: None,
                movement: Travel::Fast,
            })
            .collect::<Vec<_>>();
        self.reinforce(owner, &orders)
    }

    pub(super) fn reinforce(&mut self, owner: usize, batch: &[Reinforcement]) -> bool {
        self.buy_batch(owner, batch, None)
    }

    pub(super) fn buy_batch(
        &mut self,
        owner: usize,
        batch: &[Reinforcement],
        station: Option<usize>,
    ) -> bool {
        // Check the whole purchase before charging for any of it.
        let capacity = if let Some(stop) = station {
            match self.train_for(owner) {
                None => TRAIN_CAPACITY,
                Some(t) if t.station == Some(stop) && t.can_load() => {
                    TRAIN_CAPACITY - t.cargo.len()
                }
                Some(_) => return false,
            }
        } else {
            64
        };
        if batch.is_empty() || batch.len() > capacity {
            return false;
        }
        let team = self.side(owner);
        let (deck, mut balance, available) = self.account(owner);
        let mut stock = available.to_vec();
        let mut slots = self.free_air_slots(owner);
        let mut crews = Vec::with_capacity(batch.len());
        for &Reinforcement {
            card: index,
            pos: dest,
            gate,
            ..
        } in batch
        {
            if gate.is_some_and(|i| i >= self.map().entries[team].len()) {
                return false;
            }
            let Some(card) = deck.cards.get(index) else {
                return false;
            };
            if station.is_some() && (gate.is_some() || !card.rail_eligible()) {
                return false;
            }
            if stock.get(index).copied().unwrap_or(0) == 0
                || !dest
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= self.map().size * 0.5)
                || self.phase == Phase::Lobby && !self.deployable(owner, index, dest)
                || self.phase == Phase::Playing && catalog().units[card.unit].speed == 0.
                || self.phase == Phase::Playing
                    && !catalog().units[card.transport.unwrap_or(card.unit)].can_fly()
                    && !self.map().walkable(dest)
            {
                return false;
            }
            crews.push(if catalog().units[card.unit].category == "AIR" {
                let Some(slot) = slots.pop() else {
                    return false;
                };
                Some(Aircrew {
                    slot,
                    kills: 0,
                    points_destroyed: 0,
                    veterancy: card.veterancy,
                })
            } else {
                None
            });
            let Some(next) = balance.checked_sub(card.cost()) else {
                return false;
            };
            balance = next;
            stock[index] -= 1;
        }
        if owner < 2 {
            self.credits[owner] = balance;
            self.remaining[owner] = stock;
        } else {
            let cpu = &mut self.cpu[owner - 2];
            cpu.credits = balance;
            cpu.remaining = stock;
        }
        if let Some(stop) = station {
            self.load_train(owner, stop, batch);
            return true;
        }
        for (&item, crew) in batch.iter().zip(crews) {
            if self.phase == Phase::Lobby {
                if let Some(crew) = crew {
                    self.hangar.push(Aircraft {
                        id: self.next_id,
                        owner,
                        card: item.card,
                        crew,
                        service: Service::Refuel,
                        ready: 0,
                    });
                    self.next_id += 1;
                } else {
                    self.spawn_pair(owner, item.card, item.pos, None);
                }
            } else {
                self.enqueue(owner, item, crew);
            }
        }
        true
    }

    pub(super) fn next_delivery_tick(&self, team: usize, gate: usize) -> u32 {
        let last = self
            .deliveries
            .iter()
            .rev()
            .find(|d| d.team == team && d.gate == gate)
            .map_or(self.tick, |d| d.tick.max(self.tick));
        last + DELAY
    }

    pub(super) fn enqueue(&mut self, owner: usize, item: Reinforcement, crew: Option<Aircrew>) {
        let team = self.side(owner);
        let gate = item
            .gate
            .unwrap_or_else(|| self.nearest_gate(team, item.pos));
        self.deliveries.push(Delivery {
            crew,
            gate,
            movement: item.movement,
            team,
            owner,
            card: item.card,
            pos: item.pos,
            tick: self.next_delivery_tick(team, gate),
        });
    }

    pub(super) fn spawn_pair(
        &mut self,
        owner: usize,
        card: usize,
        pos: Point,
        crew: Option<Aircrew>,
    ) -> u32 {
        let id = self.next_id;
        let team = self.side(owner);
        let entry = self.account(owner).0.cards[card];
        let mut spawn = |kind: usize, veterancy, mounted| {
            let data = &catalog().units[kind];
            self.units.push(Unit {
                id: self.next_id,
                team,
                owner,
                kind,
                card,
                pos,
                hp: data.hp,
                supply_points: data.supply_capacity,
                morale: 100.,
                heading: if team == 0 { 0. } else { PI },
                mounted,
                born: self.tick,
                veterancy,
                ammo: data.weapons.iter().map(|w| w.ammo).collect(),
                timers: vec![0.; data.weapons.len()],
                weapons: vec![WeaponState::default(); data.weapons.len()],
                scan: (draw(&mut self.rng) * HZ as f32) as u32,
                ..Unit::default()
            });
            self.next_id += 1;
        };
        if let Some(kind) = entry.transport {
            spawn(kind, entry.veterancy, None);
        }
        spawn(entry.unit, entry.veterancy, entry.transport.map(|_| id));
        if self.units.last().is_some_and(Unit::hitched) {
            let i = self.units.len() - 1;
            self.follow_carrier(i, i - 1);
        }
        if let Some(crew) = crew {
            let u = self.units.last_mut().unwrap();
            u.air_slot = Some(crew.slot);
            u.kills = crew.kills;
            u.points_destroyed = crew.points_destroyed;
            u.veterancy = crew.veterancy;
        }
        id
    }

    pub(super) fn deliver(&mut self) {
        let mut i = 0;
        while i < self.deliveries.len() {
            if self.deliveries[i].tick > self.tick {
                i += 1;
                continue;
            }
            let d = self.deliveries.remove(i);
            let gate = self.map().entries[d.team][d.gate];
            let id = self.spawn_pair(d.owner, d.card, gate, d.crew);
            let action = d.movement.order_at(d.pos);
            self.command(d.owner, &[id], action, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_a_deployed_card_once_including_all_its_passengers() {
        let mut game = State::default();
        let pos = game.map().entries[0][0];
        let stock = game.remaining[0].clone();
        let id = game.next_id;
        assert!(game.apply(0, Order::Buy { card: 0, pos }));
        assert_eq!(game.units.len(), 2);
        let refund = |ids| Order::Command {
            ids,
            action: Action::Sell,
            queue: false,
        };
        let bought = game.clone();
        assert!(!game.apply(1, refund(vec![id])));
        assert!(!game.apply(0, refund(vec![id, id])));
        assert!(!game.apply(0, refund(vec![id + 1])));
        assert_eq!(bought, game);
        assert!(game.apply(0, refund(vec![id])));
        assert!(game.units.is_empty());
        assert_eq!(game.remaining[0], stock);
        assert_eq!(game.credits[0], START_CREDITS);
        assert!(!game.apply(0, refund(vec![id])));
    }
}
