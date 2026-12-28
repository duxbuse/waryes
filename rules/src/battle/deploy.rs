use super::*;
use crate::DEPLOYMENT_FRONT as FRONT;
use std::collections::VecDeque;
const DEPLOYMENT_GAP: f32 = 12.;

impl Aircrew {
    fn new(slot: usize, veterancy: u32) -> Self {
        Self {
            slot,
            auto_evade_disabled: false,
            kills: 0,
            points_destroyed: 0,
            promotion_points: 0,
            veterancy,
        }
    }
}

// Allow for the whole deployed model, including a gun trailing its truck.
fn deployment_radius(card: catalog::Card) -> f32 {
    let units = &catalog().units;
    let mover = &units[card.transport.unwrap_or(card.unit)];
    if card.transport.is_some() && units[card.unit].towed() {
        DEPLOYMENT_GAP / 2. + movement::DRAWBAR
    } else if mover.id == "sdf_behemoth" {
        36.
    } else if mover.helicopter {
        15.
    } else if mover.category == "TNK" {
        10.
    } else {
        DEPLOYMENT_GAP / 2.
    }
}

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

    fn deployed_footprints(&self, team: usize, moving: Option<u32>) -> Vec<(Point, f32)> {
        self.units
            .iter()
            .filter(|u| u.team == team && u.present() && Some(u.id) != moving)
            .map(|u| {
                let card = self.account(u.owner).0.cards[u.card];
                (u.pos, deployment_radius(card))
            })
            .collect()
    }

    // Keep a clear click exact. Otherwise fill compact rings, starting along
    // the front so repeated placements stay close to the requested depth.
    fn deployment_spot(
        &self,
        owner: usize,
        card: usize,
        center: Point,
        occupied: &[(Point, f32)],
    ) -> Option<Point> {
        let radius = deployment_radius(self.account(owner).0.cards[card]);
        let clear = |p| occupied.iter().all(|&(q, r)| distance(p, q) >= radius + r);
        if clear(center) {
            return Some(center);
        }
        for ring in 1..=8 {
            let reach = (DEPLOYMENT_GAP + 1.) * ring as f32;
            // Sample between the six usual neighbours to fit around obstacles.
            let samples = 24 * ring;
            for slot in 0..samples {
                let angle = slot as f32 * 2. * PI / samples as f32;
                let p = [
                    center[0] + reach * angle.sin(),
                    center[1] + reach * angle.cos(),
                ];
                if self.deployable(owner, card, p) && clear(p) && self.map().segment_open(center, p)
                {
                    return Some(p);
                }
            }
        }
        None
    }

    pub(super) fn reposition_spot(&self, u: &Unit, center: Point) -> Option<Point> {
        let occupied = self.deployed_footprints(u.team, Some(u.id));
        self.deployment_spot(u.owner, u.card, center, &occupied)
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
                            && !batch
                                .iter()
                                .any(|&(_, p)| distance(point, p) < DEPLOYMENT_GAP)
                            && !self
                                .units
                                .iter()
                                .any(|u| u.team == team && distance(point, u.pos) < DEPLOYMENT_GAP)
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

    fn charge_cards(&mut self, owner: usize, cards: impl IntoIterator<Item = usize>) -> bool {
        let (deck, mut balance, available) = self.account(owner);
        let mut stock = available.to_vec();
        for index in cards {
            let Some(card) = deck.cards.get(index) else {
                return false;
            };
            let Some(next) = balance.checked_sub(card.cost()) else {
                return false;
            };
            if stock.get(index).copied().unwrap_or(0) == 0 {
                return false;
            }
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
        true
    }

    pub(super) fn buy_plane(&mut self, owner: usize, index: usize) -> bool {
        let Some(&card) = self.account(owner).0.cards.get(index) else {
            return false;
        };
        if catalog().units[card.unit].category != "AIR" {
            return false;
        }
        let Some(slot) = self.free_air_slots(owner).pop() else {
            return false;
        };
        if !self.charge_cards(owner, [index]) {
            return false;
        }
        self.add_to_hangar(owner, index, Aircrew::new(slot, card.veterancy));
        true
    }

    fn add_to_hangar(&mut self, owner: usize, card: usize, crew: Aircrew) {
        self.hangar.push(Aircraft {
            id: self.next_id,
            owner,
            card,
            crew,
            service: Service::Refuel,
            service_until: [0; 3],
            ready: self.tick,
        });
        self.next_id += 1;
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
        let deck = self.account(owner).0;
        let mut slots = self.free_air_slots(owner);
        let mut occupied =
            (self.phase == Phase::Lobby).then(|| self.deployed_footprints(team, None));
        let mut purchases = Vec::with_capacity(batch.len());
        for mut item in batch.iter().copied() {
            let Reinforcement {
                card: index,
                pos: dest,
                gate,
                ..
            } = item;
            if gate.is_some_and(|i| i >= self.map().entries[team].len()) {
                return false;
            }
            let Some(card) = deck.cards.get(index) else {
                return false;
            };
            if station.is_some() && (gate.is_some() || !card.rail_eligible()) {
                return false;
            }
            if !dest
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
            let crew = if catalog().units[card.unit].category == "AIR" {
                let Some(slot) = slots.pop() else {
                    return false;
                };
                Some(Aircrew::new(slot, card.veterancy))
            } else {
                if let Some(occupied) = &mut occupied {
                    let Some(pos) = self.deployment_spot(owner, index, dest, occupied) else {
                        return false;
                    };
                    occupied.push((pos, deployment_radius(*card)));
                    item.pos = pos;
                }
                None
            };
            purchases.push((item, crew));
        }
        if !self.charge_cards(owner, batch.iter().map(|item| item.card)) {
            return false;
        }
        if let Some(stop) = station {
            self.load_train(owner, stop, batch);
            return true;
        }
        for (item, crew) in purchases {
            if self.phase == Phase::Lobby {
                if let Some(crew) = crew {
                    self.add_to_hangar(owner, item.card, crew);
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
        last + DELIVERY_DELAY_TICKS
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
        let deck = self.account(owner).0;
        let entry = deck.cards[card];
        let vanguard = catalog().divisions[deck.division].faction == "vanguard";
        let mut spawn = |kind: usize, veterancy, mounted| {
            let data = &catalog().units[kind];
            self.units.push(Unit {
                id: self.next_id,
                team,
                owner,
                kind,
                vanguard_supply: vanguard && data.id.starts_with("support_"),
                card,
                pos,
                hp: data.hp,
                supply_points: data.supply_capacity,
                morale: Unit::MAX_MORALE,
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
            u.auto_evade_disabled = crew.auto_evade_disabled;
            u.kills = crew.kills;
            u.points_destroyed = crew.points_destroyed;
            u.promotion_points = crew.promotion_points;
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
    fn repeated_deployment_spaces_transports_around_the_click() {
        let mut game = State::default();
        let pos = game.map().entries[0][0];
        for _ in 0..8 {
            assert!(game.apply(0, Order::Buy { card: 0, pos }));
        }
        assert_eq!(game.units.len(), 16);
        assert_eq!(game.units[0].pos, pos);
        let (pairs, _) = game.units.as_chunks::<2>();
        for (i, [carrier, passenger]) in pairs.iter().enumerate() {
            assert_eq!(passenger.mounted, Some(carrier.id));
            assert_eq!(passenger.pos, carrier.pos);
            assert!(game.deployable(0, carrier.card, carrier.pos));
            assert!(distance(pos, carrier.pos) <= 48.);
            for [other, _] in &pairs[..i] {
                assert!(distance(carrier.pos, other.pos) >= 12.);
            }
        }
    }

    #[test]
    fn deployment_batch_reserves_space_at_the_front_before_spawning() {
        let mut game = State::default();
        let pos = [game.deployment_edge(0, 0), game.map().entries[0][0][1]];
        assert!(game.purchase(0, &[(0, pos); 4]));
        let mut placed = Vec::new();
        for u in game.units.iter().filter(|u| u.present()) {
            assert!(game.deployable(0, u.card, u.pos));
            assert!(placed.iter().all(|&p| distance(p, u.pos) >= 12.));
            placed.push(u.pos);
        }
        assert_eq!(placed.len(), 4);
    }

    #[test]
    fn reposition_keeps_clear_of_allies_and_ignores_its_own_transport_pair() {
        let mut game = State::default();
        assert!(game.add_guest(0, game.decks[0].clone()));
        let pos = game.map().entries[0][0];
        assert!(game.apply(2, Order::Buy { card: 0, pos }));
        let id = game.next_id;
        let start = game.map().entries[0][1];
        assert!(game.apply(
            0,
            Order::Buy {
                card: 0,
                pos: start
            }
        ));
        assert!(game.command(0, &[id], Action::Reposition([pos[0] + 1., pos[1]]), false));
        let landing = game.units[2].pos;
        assert!((12.0..=28.0).contains(&distance(landing, pos)));
        assert_eq!(game.units[0].pos, pos);
        assert_eq!(game.units[3].pos, landing);
        assert!(game.command(0, &[id], Action::Reposition(landing), false));
        assert_eq!(game.units[2].pos, landing);
    }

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

#[test]
fn shared_logistics_take_the_purchasers_livery_even_on_one_team() {
    let mut game = State::default();
    for (i, faction) in ["sdf", "vanguard"].into_iter().enumerate() {
        let deck = catalog()
            .starters
            .iter()
            .find(|d| catalog().divisions[d.division].faction == faction)
            .unwrap()
            .clone();
        let truck = deck
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "support_truck")
            .unwrap();
        assert!(game.add_guest(0, deck));
        game.spawn_pair(i + 2, truck, [0., 0.], None);
    }
    let view = game.for_seat(3);
    assert_eq!(view.units[0].kind, view.units[1].kind);
    assert!(!view.units[0].vanguard_supply);
    assert!(view.units[1].vanguard_supply);
}
