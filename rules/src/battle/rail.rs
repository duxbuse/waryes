//! Reinforcement trains on the map's freight corridors. Distances follow the same eased
//! curves and yard centrelines as the terrain, including the canal crossings.
use super::*;
use catalog::Card;
use glam::Vec2;
use std::sync::OnceLock;

pub struct RailStop {
    pub name: &'static str,
    pub flag: usize,
    pub platform: Point,
    pub exit: Point,
    pub metres: f32,
}

pub struct FreightLine {
    points: Vec<(f32, Vec2)>,
    pub stops: Vec<RailStop>,
    kind: usize,
}

// Yard IDs follow the physical track from each team's edge. A flag opens
// one unloading platform. Intervening yards are through tracks only.
type Service = &'static [(usize, Option<usize>)];
const SERVICES: [[Service; 2]; maps::COUNT] = [
    // Black Isle: Coldwatch / Plough and Granary / Eastgate.
    [
        &[(1, Some(0)), (22, Some(2))],
        &[(8, Some(3)), (7, None), (23, Some(1))],
    ],
    // Cinder Airport: the northern branch of the freight loop to Bourse.
    [
        &[(1, Some(0)), (38, Some(6))],
        &[(57, None), (31, Some(3)), (41, Some(6))],
    ],
    // Iron Basin: Pumps and Red Hill to Smelter, Ore Yard to Refinery.
    [
        &[
            (10, Some(2)),
            (4, None),
            (2, None),
            (0, Some(0)),
            (12, Some(6)),
        ],
        &[(3, Some(1)), (1, None), (13, None), (17, Some(7))],
    ],
    // Bleak Sound: the two piers, then north to Pass.
    [
        &[
            (27, None),
            (10, Some(2)),
            (21, Some(7)),
            (17, Some(5)),
            (13, Some(4)),
        ],
        &[
            (28, None),
            (11, Some(3)),
            (22, Some(8)),
            (18, Some(6)),
            (14, Some(4)),
        ],
    ],
    // The Crown: advance through each fort to Beacon or Citadel.
    [
        &[(10, Some(2)), (6, None), (16, Some(4)), (22, Some(8))],
        &[(11, Some(3)), (7, None), (17, Some(5)), (23, Some(9))],
    ],
];

impl FreightLine {
    fn build(map_id: usize, team: usize) -> Self {
        let map = maps::get(map_id);
        let rail = map.railway();
        let yards = SERVICES[map_id][team];
        let mut line = Self {
            points: Vec::new(),
            stops: Vec::new(),
            kind: catalog()
                .units
                .iter()
                .position(|d| d.category == "RAIL")
                .unwrap(),
        };
        let entry = rail
            .extensions
            .iter()
            .find(|e| e.from == yards[0].0)
            .unwrap();
        for &p in entry.path.iter().rev() {
            line.push(p.clamp(Vec2::splat(-map.size * 0.5), Vec2::splat(map.size * 0.5)));
        }
        for (i, &(id, flag)) in yards.iter().enumerate() {
            if i > 0 {
                let prev = yards[i - 1].0;
                let r = rail
                    .routes
                    .iter()
                    .find(|r| (r.from, r.to) == (prev, id) || (r.to, r.from) == (prev, id))
                    .unwrap();
                if r.from == prev {
                    for &p in &r.path {
                        line.push(p);
                    }
                } else {
                    for &p in r.path.iter().rev() {
                        line.push(p);
                    }
                }
            }
            let at = rail.stops.iter().find(|s| s.id == id).unwrap().at;
            line.push(at);
            if let Some(flag) = flag {
                let yard = &map.buildings[id];
                let exit = yard
                    .portals()
                    .into_iter()
                    .filter_map(|p| map.nearby_ground(p))
                    .min_by(|a, b| {
                        at.distance_squared((*a).into())
                            .total_cmp(&at.distance_squared((*b).into()))
                    })
                    .expect("rail yard road access");
                line.stops.push(RailStop {
                    name: yard.name,
                    flag,
                    platform: at.into(),
                    exit,
                    metres: line.points.last().unwrap().0,
                });
            }
        }
        line
    }

    fn push(&mut self, p: Vec2) {
        let along = if let Some(&(m, last)) = self.points.last() {
            let d = last.distance(p);
            if d < 0.01 {
                return;
            }
            m + d
        } else {
            0.
        };
        self.points.push((along, p));
    }

    pub fn track(&self) -> impl Iterator<Item = (f32, Point)> + '_ {
        self.points.iter().map(|&(m, p)| (m, p.into()))
    }

    /// Project an interpolated client position onto the nearest rail segment.
    pub fn distance_along(&self, p: Point) -> f32 {
        let p = Vec2::from(p);
        self.points
            .array_windows::<2>()
            .map(|&[(start, a), (end, b)]| {
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.);
                (a.lerp(b, t).distance_squared(p), start + (end - start) * t)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
            .1
    }

    pub fn pose(&self, metres: f32) -> (Point, f32) {
        let i = self
            .points
            .partition_point(|&(m, _)| m < metres)
            .clamp(1, self.points.len() - 1);
        let (start, a) = self.points[i - 1];
        let (end, b) = self.points[i];
        (
            a.lerp(b, ((metres - start) / (end - start)).clamp(0., 1.))
                .into(),
            (b - a).to_angle(),
        )
    }

    fn pace(&self) -> f32 {
        catalog().units[self.kind].road_mps() * STEP
    }
}

pub fn freight_line(map_id: usize, team: usize) -> Option<&'static FreightLine> {
    static LINES: [[OnceLock<FreightLine>; 2]; maps::COUNT] =
        [const { [const { OnceLock::new() }; 2] }; maps::COUNT];
    let line = LINES.get(map_id)?.get(team)?;
    Some(line.get_or_init(|| FreightLine::build(map_id, team)))
}

impl Unit {
    pub fn train(&self) -> bool {
        self.data().category == "RAIL"
    }
}

impl Card {
    pub fn rail_eligible(self) -> bool {
        let mover = &catalog().units[self.transport.unwrap_or(self.unit)];
        !mover.can_fly() && mover.speed > 0. && !catalog().units[self.unit].can_fly()
    }
}

#[derive(Clone, Copy)]
pub struct RailOption {
    pub station: usize,
    pub stop: &'static RailStop,
    pub arrival: u32,
    pub road_arrival: u32,
}

impl Train {
    pub const DERAILMENT_HEALTH: f32 = 0.5;

    pub fn derailed(&self) -> bool {
        self.wrecked_wagons > 0
    }

    pub fn can_load(&self) -> bool {
        self.depart.is_none() && self.cargo.len() < TRAIN_CAPACITY
    }

    pub fn ready(&self) -> Option<u32> {
        self.depart.map(|tick| tick.saturating_add(TRAIN_COOLDOWN))
    }
}

impl State {
    pub(super) fn inbound(&self) -> impl Iterator<Item = &Delivery> {
        self.deliveries
            .iter()
            .chain(self.trains.iter().flat_map(|t| &t.cargo))
    }

    pub fn train_for(&self, owner: usize) -> Option<&Train> {
        self.trains.iter().find(|t| t.owner == owner)
    }

    pub fn connected_stops(&self, team: usize) -> usize {
        let Some(line) = freight_line(self.map_id, team) else {
            return 0;
        };
        line.stops
            .iter()
            .take_while(|s| {
                let zone = &self.zones[s.flag];
                zone.owner == Some(team) && !zone.contested && zone.capturing.is_none()
            })
            .count()
    }

    /// Compare arrival at the actual rally point. The first booking fixes the
    /// stop for this departure. Each later purchase retains its own orders.
    pub fn rail_option(&self, owner: usize, item: Reinforcement) -> Option<RailOption> {
        self.rail_option_to(owner, item, None)
    }

    pub fn rail_option_to(
        &self,
        owner: usize,
        item: Reinforcement,
        requested: Option<usize>,
    ) -> Option<RailOption> {
        if self.phase != Phase::Playing || owner >= 2 + self.cpu.len() {
            return None;
        }
        let team = self.side(owner);
        let line = freight_line(self.map_id, team)?;
        let train = self.train_for(owner);
        if train.is_some_and(|t| !t.can_load()) {
            return None;
        }
        let card = *self.account(owner).0.cards.get(item.card)?;
        if !card.rail_eligible() || !self.map().walkable(item.pos) {
            return None;
        }
        let n = self.connected_stops(team);
        if n == 0 {
            return None;
        }
        // Travel estimates assume the player sends the train now.
        let gate = item
            .gate
            .unwrap_or_else(|| self.nearest_gate(team, item.pos));
        let start = *self.map().entries[team].get(gate)?;
        let travel =
            |start| estimate::travel_ticks(self.map(), start, item.pos, card, item.movement);
        let road_arrival = self
            .next_delivery_tick(team, gate)
            .checked_add(travel(start)?)?;
        line.stops[..n]
            .iter()
            .enumerate()
            .filter(|(idx, _)| requested.is_none_or(|stop| stop == *idx))
            .filter(|(idx, _)| train.is_none_or(|t| t.station == Some(*idx)))
            .filter_map(|(station, stop)| {
                let drive = travel(stop.exit)?;
                let arrival =
                    (self.tick + TRAIN_UNLOAD + (stop.metres / line.pace()).ceil() as u32)
                        .checked_add(drive)?;
                Some(RailOption {
                    station,
                    stop,
                    arrival,
                    road_arrival,
                })
            })
            .min_by_key(|r| r.arrival)
    }

    pub(super) fn book_train(
        &mut self,
        owner: usize,
        batch: &[Reinforcement],
        station: Option<usize>,
    ) -> bool {
        let Some(option) = batch
            .first()
            .and_then(|&item| self.rail_option_to(owner, item, station))
        else {
            return false;
        };
        self.buy_batch(owner, batch, Some(option.station))
    }

    pub(super) fn load_train(&mut self, owner: usize, station: usize, batch: &[Reinforcement]) {
        let team = self.side(owner);
        let items: Vec<_> = batch
            .iter()
            .map(|item| Delivery {
                owner,
                team,
                card: item.card,
                pos: item.pos,
                movement: item.movement,
                gate: self.nearest_gate(team, item.pos),
                tick: self.tick,
                crew: None,
            })
            .collect();
        if let Some(t) = self.trains.iter_mut().find(|t| t.owner == owner) {
            t.cargo.extend(items);
        } else {
            self.trains.push(Train {
                owner,
                team,
                depart: None,
                station: Some(station),
                metres: 0.,
                engine: None,
                unload_at: None,
                cargo: items,
                wrecked_wagons: 0,
            });
        }
    }

    pub(super) fn refund_train(&mut self, owner: usize) -> bool {
        let Some(i) = self
            .trains
            .iter()
            .position(|t| t.owner == owner && t.depart.is_none())
        else {
            return false;
        };
        for item in self.trains.remove(i).cargo {
            self.refund_card(owner, item.card);
        }
        true
    }

    pub(super) fn send_train(&mut self, owner: usize) -> bool {
        let Some(i) = self
            .trains
            .iter()
            .position(|t| t.owner == owner && t.depart.is_none())
        else {
            return false;
        };
        let train = &self.trains[i];
        let team = train.team;
        if train.cargo.is_empty()
            || !train
                .station
                .is_some_and(|stop| stop < self.connected_stops(team))
        {
            return false;
        }
        let line = freight_line(self.map_id, team).unwrap();
        let (pos, heading) = line.pose(0.);
        self.trains[i].depart = Some(self.tick);
        self.trains[i].engine = Some(self.next_id);
        self.units.push(Unit {
            id: self.next_id,
            kind: line.kind,
            team,
            owner,
            pos,
            heading,
            hp: catalog().units[line.kind].hp,
            morale: Unit::MAX_MORALE,
            born: self.tick,
            ..Default::default()
        });
        self.next_id += 1;
        true
    }

    pub(super) fn advance_trains(&mut self) {
        if self.trains.is_empty() {
            return;
        }
        let mut trains = std::mem::take(&mut self.trains);
        for t in &mut trains {
            // Loading manifests stay at their chosen station until explicitly sent or refunded.
            let Some(engine) = t.engine else { continue };
            let line = freight_line(self.map_id, t.team).unwrap();
            // Combat removes dead units before deliveries, even on the
            // final unloading tick. The manifest outlives its locomotive.
            let Some(idx) = self.index(engine) else {
                t.wrecked_wagons = t.cargo.len();
                t.unload_at = None;
                t.engine = None;
                let wreck = line.pose(t.metres).0;
                self.discharge(t, wreck);
                continue;
            };
            let connected = self.connected_stops(t.team);
            if t.station.is_some_and(|i| i >= connected) {
                t.station = connected.checked_sub(1);
                t.unload_at = None;
            }
            let target = t.station.map_or(0., |i| line.stops[i].metres);
            let unit = &mut self.units[idx];
            let delta = target - t.metres;
            if delta != 0. {
                t.metres = if delta.abs() <= line.pace() {
                    target
                } else {
                    t.metres + line.pace() * delta.signum()
                };
                let (pos, yaw) = line.pose(t.metres);
                unit.pos = pos;
                unit.heading = yaw;
            }
            if t.metres == target
                && self.tick >= *t.unload_at.get_or_insert(self.tick + TRAIN_UNLOAD)
            {
                self.units.remove(idx);
                t.engine = None;
                let exit = t.station.map_or_else(
                    || self.nearest_entry(t.team, line.pose(0.).0),
                    |i| line.stops[i].exit,
                );
                self.discharge(t, exit);
            }
        }
        trains.retain(|t| !t.cargo.is_empty() || t.ready().is_some_and(|ready| self.tick < ready));
        self.trains = trains;
    }

    fn discharge(&mut self, t: &mut Train, centre: Point) {
        // A rail bridge need not be passable to vehicles. Search outwards
        // from the wreck for a bank and scatter each survivor onto dry ground.
        let map = &self.map().clone();
        let wreck = t.derailed().then(|| {
            let line = freight_line(self.map_id, t.team).unwrap();
            Vec2::from_angle(line.pose(t.metres).1)
        });
        // Leave space beside the wreck and avoid dropping either side
        // on top of a unit already fighting at the exit.
        let mut spots = landing_spots(map, centre).filter(|&p| {
            wreck.is_none_or(|axis| {
                let offset = Vec2::from(p) - Vec2::from(centre);
                offset.perp_dot(axis).abs() > 16. || offset.dot(axis) > 16.
            })
        });
        let mut next_spot = |units: &[Unit]| {
            spots
                .find(|&p| {
                    units
                        .iter()
                        .all(|u| !u.present() || distance(u.pos, p) > 12.)
                })
                .expect("accessible ground near railway")
        };
        for d in t.cargo.drain(..) {
            let pos = next_spot(&self.units);
            let start = self.units.len();
            let id = self.spawn_pair(t.owner, d.card, pos, None);
            if wreck.is_some() {
                for i in start..self.units.len() {
                    self.units[i].hp *= Train::DERAILMENT_HEALTH;
                    if self.units[i].mounted.take().is_some() {
                        self.units[i].pos = next_spot(&self.units);
                    }
                }
            } else {
                self.command(t.owner, &[id], d.movement.order_at(d.pos), false);
            }
        }
    }
}

fn landing_spots(map: &maps::Map, centre: Point) -> impl Iterator<Item = Point> + '_ {
    std::iter::once(centre)
        .chain((1..=100).flat_map(move |ring| {
            let n = ring * 6;
            (0..n).map(move |i| {
                let r = ring as f32 * 18.;
                let angle = i as f32 * 2. * PI / n as f32;
                [centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]
            })
        }))
        .filter(|&p| map.walkable(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn match_at_ward() -> State {
        let mut s = State::default();
        assert!(s.apply(
            0,
            Order::Setup {
                map: 1,
                difficulty: 1
            }
        ));
        assert!(s.add_guest(0, s.decks[0].clone()));
        for seat in 0..=2 {
            assert!(s.apply(seat, Order::Ready));
        }
        for (i, team) in [(0, 0), (3, 1), (6, 0)] {
            s.zones[i].owner = Some(team);
        }
        s
    }
    fn request(s: &State) -> Reinforcement {
        Reinforcement {
            card: 0,
            pos: s.map().zones[6].pos,
            gate: None,
            movement: Travel::Fast,
        }
    }
    fn advance_to(s: &mut State, tick: u32) {
        while s.tick < tick {
            s.step();
        }
    }

    #[test]
    fn allied_train_bookings_and_cooldowns_are_independent_and_private() {
        let mut s = match_at_ward();
        let order = Order::Rail(vec![request(&s)]);
        assert!(s.apply(0, order.clone()));
        assert!(s.apply(0, Order::SendTrain));
        assert_eq!(s.units.len(), 1);
        assert!(s.units[0].data().ground_sight().is_none());
        assert!(s.apply(2, order.clone()));
        let guest = s.for_seat(2);
        assert_eq!(guest.trains.len(), 1);
        assert_eq!(guest.trains[0].depart, None);
        assert!(!s.apply(0, Order::SendTrain));
        assert!(!s.apply(0, Order::RefundTrain));
        assert_eq!(guest.trains[0].cargo[0].owner, 0);
        assert!(s.for_seat(1).trains.is_empty());
        assert!(s.for_seat(1).units.is_empty());
        assert!(!s.apply(0, order.clone()));
        assert!(!s.apply(
            0,
            Order::Command {
                ids: vec![s.units[0].id],
                action: Action::Move([0., 0.]),
                queue: false
            }
        ));
        advance_to(&mut s, 60 * HZ);
        assert!(s.train_for(2).unwrap().engine.is_none());
        assert!(s.apply(2, Order::SendTrain));
        assert_eq!(
            s.train_for(2).unwrap().ready(),
            Some(60 * HZ + TRAIN_COOLDOWN)
        );
        let ready = TRAIN_COOLDOWN;
        advance_to(&mut s, ready - 1);
        assert!(!s.apply(0, order.clone()));
        s.step();
        assert!(s.apply(0, order.clone()));
        assert!(!s.apply(2, order));
    }

    #[test]
    fn explicit_station_must_be_connected_and_match_the_departure() {
        for team in 0..2 {
            let mut s = match_at_ward();
            let line = freight_line(1, team).unwrap();
            let item = Reinforcement {
                pos: line.stops[0].exit,
                ..request(&s)
            };
            let order = |station| Order::RailTo {
                station,
                batch: vec![item],
            };
            s.zones[6].owner = None;
            let before = s.clone();
            assert!(!s.apply(team, order(1)));
            assert!(!s.apply(team, order(usize::MAX)));
            assert_eq!(s, before);
            s.zones[6].owner = Some(team);
            assert_eq!(s.rail_option(team, item).unwrap().station, 0);
            assert!(s.apply(team, order(1)));
            assert_eq!(s.trains[0].station, Some(1));
            let booked = s.clone();
            assert!(!s.apply(team, order(0)));
            assert_eq!(s, booked);
            assert!(s.apply(team, order(1)));
            assert_eq!(s.trains[0].cargo.len(), 2);
        }
    }

    #[test]
    fn service_on_both_sides_unloads_at_a_road_exit_and_honours_each_order() {
        for team in 0..2 {
            let mut s = match_at_ward();
            s.zones[6].owner = Some(team);
            let line = freight_line(1, team).unwrap();
            let stop = &line.stops[1];
            let mut item = request(&s);
            item.pos = stop.exit;
            let opt = s.rail_option(team, item).unwrap();
            assert_eq!(opt.station, 1);
            assert!(opt.arrival < opt.road_arrival);
            assert!(
                line.track()
                    .all(|(_, p)| p.iter().all(|v| v.abs() <= 10_000.))
            );
            let first = Reinforcement {
                pos: s.map().zones[6].pos,
                ..item
            };
            let second = Reinforcement {
                pos: s.map().entries[team][1],
                movement: Travel::Normal,
                ..item
            };
            assert!(s.apply(team, Order::Rail(vec![item, first, second])));
            assert!(s.apply(team, Order::SendTrain));
            assert!(s.units[0].train());
            while s.trains[0].unload_at.is_none() {
                s.step();
            }
            let until = s.trains[0].unload_at.unwrap();
            assert!(until.abs_diff(opt.arrival) < 6);
            advance_to(&mut s, until - 1);
            assert_eq!(s.units.len(), 1);
            s.step();
            assert_eq!(s.units[0].pos, stop.exit);
            let roots = s.units.iter().filter(|u| u.present()).collect::<Vec<_>>();
            assert_eq!(roots.len(), 3);
            assert_eq!(roots[1].orders.first(), Some(&Action::Fast(first.pos)));
            assert_eq!(roots[2].orders.first(), Some(&Action::Move(second.pos)));
            assert!(
                s.units
                    .iter()
                    .all(|u| u.hp == u.data().hp && s.map().walkable(u.pos))
            );
        }
    }

    #[test]
    fn paid_orders_fall_back_without_duplication_when_flags_change_hands() {
        let mut s = match_at_ward();
        let mut item = request(&s);
        let line = freight_line(1, 0).unwrap();
        item.pos = line.stops[1].exit;
        let order = Order::Rail(vec![item]);
        assert!(s.apply(0, order.clone()));
        let paid = s.credits[0];
        let mut cancelled = s.clone();
        cancelled.zones[0].owner = Some(1);
        cancelled.step();
        assert!(cancelled.deliveries.is_empty());
        assert_eq!(cancelled.credits[0], paid);
        assert!(!cancelled.apply(0, order));
        assert!(!cancelled.apply(0, Order::SendTrain));
        assert!(cancelled.apply(0, Order::RefundTrain));
        assert!(cancelled.trains.is_empty());
        assert_eq!(cancelled.credits[0], START_CREDITS);
        assert!(!cancelled.apply(0, Order::RefundTrain));
        assert!(s.apply(0, Order::SendTrain));
        advance_to(&mut s, 120 * HZ);
        assert!(s.trains[0].metres > line.stops[0].metres);
        s.zones[6].owner = Some(1);
        while !s.trains[0].cargo.is_empty() {
            s.step();
        }
        assert_eq!(s.units[0].pos, line.stops[0].exit);
        assert_eq!(s.units.len(), 2);
        assert_eq!(s.remaining[0][0] + 1, cancelled.remaining[0][0]);
    }

    #[test]
    fn derailment_over_the_canal_separates_all_squads_and_carriers_at_half_health() {
        let mut s = match_at_ward();
        let mut item = request(&s);
        item.pos = freight_line(1, 0).unwrap().stops[1].exit;
        assert!(s.apply(0, Order::Rail(vec![item; 5])));
        assert!(s.apply(0, Order::SendTrain));
        while s.map().ground(s.units[0].pos) && s.units[0].train() {
            s.step();
        }
        let wreck = s.units[0].pos;
        assert!(!s.map().ground(wreck));
        s.units[0].hp = 0.;
        s.step();
        assert_eq!(s.units.len(), 10);
        for (i, u) in s.units.iter().enumerate() {
            assert_eq!(u.hp, u.data().hp / 2.);
            assert!(u.present() && s.map().walkable(u.pos));
            assert!(distance(wreck, u.pos) < 600.);
            assert!(u.orders.is_empty() && s.units[..i].iter().all(|other| other.pos != u.pos));
        }
        assert_eq!(s.trains[0].wrecked_wagons, 5);
        assert!(s.trains[0].cargo.is_empty());
        s.step();
        assert_eq!(s.units.len(), 10);
        assert!(!s.apply(0, Order::Rail(vec![item])));
    }

    #[test]
    fn oversized_rail_batch_is_rejected_atomically_even_when_partly_loaded() {
        let mut s = match_at_ward();
        let item = request(&s);
        assert!(!s.apply(0, Order::SendTrain));
        assert!(!s.apply(0, Order::Rail(vec![item; 6])));
        assert!(s.apply(0, Order::Rail(vec![item; 4])));
        let before = s.clone();
        assert!(!s.apply(0, Order::Rail(vec![item; 2])));
        assert_eq!(s, before);
        assert!(s.apply(0, Order::Rail(vec![item])));
        assert!(s.apply(0, Order::SendTrain));
        assert_eq!(s.trains[0].cargo.len(), 5);
    }

    #[test]
    fn invalid_rail_manifest_cannot_consume_credits_stock_or_an_air_slot() {
        let mut s = match_at_ward();
        let item = request(&s);
        let aircraft = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].can_fly())
            .unwrap();
        let before = s.clone();
        for bad in [
            Reinforcement {
                card: aircraft,
                ..item
            },
            Reinforcement {
                gate: Some(0),
                ..item
            },
            Reinforcement {
                pos: [f32::NAN, 0.],
                ..item
            },
        ] {
            assert!(!s.apply(0, Order::Rail(vec![item, bad])));
            assert_eq!(s, before);
        }
        s.zones[0].contested = true;
        assert!(!s.apply(0, Order::Rail(vec![item])));
    }
    #[test]
    fn enemy_tank_fire_can_derail_a_moving_armoured_train() {
        let mut s = match_at_ward();
        s.enable_combat_feedback();
        assert!(s.apply(0, Order::Rail(vec![request(&s)])));
        assert!(s.apply(0, Order::SendTrain));
        advance_to(&mut s, 10 * HZ);
        let engine = s.units[0].id;
        assert_eq!(s.units[0].data().armor, [20., 14., 8., 4.]);
        let [x, z] = s.units[0].pos;
        for n in 0..6 {
            let pos = s
                .map()
                .nearby_ground([x + 160. + n as f32 * 34., z + 18.])
                .unwrap();
            s.spawn_pair(1, 2, pos, None);
        }
        let mut spotted = false;
        for _ in 0..20 * HZ {
            s.step();
            if s.trains[0].derailed() {
                break;
            }
            if !spotted && s.visible(&s.units[0]) {
                let enemy = s.for_seat(1);
                assert!(enemy.trains.is_empty());
                spotted = enemy.units.iter().any(|u| u.id == engine);
            }
        }
        assert!(spotted);
        assert!(s.trains[0].derailed());
        assert_eq!(s.kills[1], 1);
        let wreck = freight_line(1, 0).unwrap().pose(s.trains[0].metres).0;
        for survivor in s.units.iter().filter(|u| u.owner == 0) {
            assert!(distance(survivor.pos, wreck) > 12.);
            assert!(
                s.units
                    .iter()
                    .filter(|other| other.owner != 0)
                    .all(|u| distance(u.pos, survivor.pos) > 12.)
            );
        }
        assert!(
            s.for_seat(0)
                .combat
                .iter()
                .any(|e| e.impact.is_some_and(|i| i.outcome == Outcome::Destroyed))
        );
        assert_eq!(
            s.units
                .iter()
                .filter(|u| u.owner == 0 && u.present() && u.hp == u.data().hp / 2.)
                .count(),
            2
        );
    }
    #[test]
    fn every_map_has_rail_from_both_edges() {
        for map_id in 0..maps::COUNT {
            let map = maps::get(map_id);
            for team in 0..2 {
                let line = freight_line(map_id, team).unwrap();
                assert!(line.stops.len() >= 2);
                let entry = Vec2::from(line.pose(0.).0);
                assert_eq!(entry.abs().max_element(), map.size / 2.);
                assert_eq!(entry.x.signum(), if team == 0 { -1. } else { 1. });
                for &[(_, a), (_, b), (_, c)] in line.points.array_windows() {
                    assert!(
                        (b - a).dot(c - b) > 0.,
                        "{} {team} turns back at {b}",
                        map.name
                    );
                }
                let mut game = State::default();
                assert!(game.apply(
                    0,
                    Order::Setup {
                        map: map_id,
                        difficulty: 1
                    }
                ));
                for seat in 0..2 {
                    assert!(game.apply(seat, Order::Ready));
                }
                for (station, stop) in line.stops.iter().enumerate() {
                    assert!(map.walkable(stop.exit) && distance(stop.platform, stop.exit) < 150.);
                    assert_eq!(game.connected_stops(team), station);
                    game.zones[stop.flag].owner = Some(team);
                    let mut s = game.clone();
                    let item = Reinforcement {
                        card: 0,
                        pos: stop.exit,
                        gate: None,
                        movement: Travel::Fast,
                    };
                    let opt = s.rail_option_to(team, item, Some(station)).unwrap();
                    // Both sides need a useful fast entry, even if road wins
                    // later on a winding route through the mountains.
                    if station == 0 {
                        assert!(opt.arrival < opt.road_arrival, "{}", stop.name);
                    }
                    assert!(s.apply(
                        team,
                        Order::RailTo {
                            station,
                            batch: vec![item]
                        }
                    ));
                    assert!(s.apply(team, Order::SendTrain));
                    while s.tick < opt.arrival + HZ
                        && s.train_for(team).is_some_and(|t| !t.cargo.is_empty())
                    {
                        s.step();
                    }
                    assert_eq!(s.units[0].pos, stop.exit, "{} at {}", map.name, stop.name);
                    assert!(s.tick.abs_diff(opt.arrival) < HZ);
                    assert!(!s.units[0].train());
                }
            }
        }
    }
}
