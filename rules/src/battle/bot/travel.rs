use super::*;

pub(super) fn field_seconds(mover: &UnitType, metres: f32) -> f32 {
    // Keep the 1 km/h floor for immobile cards below walking speed.
    metres / mover.field_mps().max(catalog::metres_per_second(1.))
}

pub(super) fn road_mobile(mover: &UnitType) -> bool {
    !mover.can_fly()
        && (!mover.can_be_transported || mover.capacity > 0)
        && mover.speed > 0.
        && mover.road > mover.speed
}

fn long_march(mover: &UnitType, metres: f32) -> bool {
    road_mobile(mover) && metres >= 2000.
}

#[derive(Clone, Copy)]
pub(super) struct Purchase {
    pub item: Reinforcement,
    pub station: Option<usize>,
}

impl State {
    pub(super) fn purchase_route(
        &self,
        owner: usize,
        card: usize,
        pos: Point,
        movement: Travel,
        stations: &[usize],
    ) -> Option<(Purchase, u32)> {
        let unit = self.account(owner).0.cards[card];
        let order = Reinforcement {
            card,
            pos,
            gate: None,
            movement,
        };
        let road = self.reinforcement_route(self.side(owner), unit, pos, movement);
        let mut deadline = road.map_or(self.duration(), |(_, tick)| tick);
        let mut best = road.map(|(gate, _)| Purchase {
            item: Reinforcement {
                gate: Some(gate),
                ..order
            },
            station: None,
        });
        if unit.rail_eligible() && !stations.is_empty() {
            let line = freight_line(self.map_id, self.side(owner))?;
            let mover = &catalog().units[unit.transport.unwrap_or(unit.unit)];
            for &station in stations {
                // Estimate the same road detour the CPU will use after unloading.
                let exit = line.stops[station].exit;
                let route = if long_march(mover, distance(exit, pos)) {
                    Travel::Fast
                } else {
                    movement
                };
                if let Some(r) = self.rail_option_to(
                    owner,
                    Reinforcement {
                        movement: route,
                        ..order
                    },
                    Some(station),
                ) && r.arrival < deadline
                {
                    best = Some(Purchase {
                        item: order,
                        station: Some(station),
                    });
                    deadline = r.arrival;
                }
            }
        }
        best.map(|purchase| (purchase, deadline))
    }

    pub(super) fn order_purchase(
        &mut self,
        owner: usize,
        purchase: Purchase,
        plan: &mut Plan,
    ) -> bool {
        let booked = self.buy_batch(owner, &[purchase.item], purchase.station);
        plan.report.rail_units += u32::from(booked && purchase.station.is_some());
        booked
    }

    // Check the nearest gate first. If a second gate cannot win even at
    // top speed in a straight line, skip its path search. Flights use the
    // nearest gate whose air corridor was checked by objectives().
    pub(super) fn reinforcement_route(
        &self,
        team: usize,
        card: catalog::Card,
        dest: Point,
        movement: Travel,
    ) -> Option<(usize, u32)> {
        let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
        let map = self.map();
        let gates = &map.entries[team];
        let nearest = self.nearest_gate(team, dest);
        let top_speed = card.top_speed_mps();
        let mut deadline = self.duration();
        let mut best = None;
        for gate in std::iter::once(nearest)
            .chain((0..gates.len()).filter(|&g| g != nearest && !mover.can_fly()))
        {
            let start = gates[gate];
            let departure = self.next_delivery_tick(team, gate);
            let metres = distance(start, dest);
            let reach = top_speed * deadline.saturating_sub(departure) as f32 / HZ as f32;
            if metres >= reach {
                continue;
            }
            // Move keeps its orders but uses the Fast route at spawn.
            let route = if long_march(mover, metres) {
                Travel::Fast
            } else {
                movement
            };
            if let Some(ticks) = estimate::travel_ticks(map, start, dest, card, route)
                && departure.saturating_add(ticks) < deadline
            {
                deadline = departure + ticks;
                best = Some((gate, deadline));
            }
        }
        best
    }
}

impl Unit {
    // Choose the same waypoints as Fast for long vehicle trips without
    // changing the order. In particular, Move still scans and halts
    // for contacts from the first tick. Short tactical moves stay direct.
    pub(super) fn plan_march(&mut self, map: &maps::Map) {
        let [Action::Move(dest)] = self.orders.as_slice() else {
            return;
        };
        let d = self.data();
        if !long_march(d, distance(self.pos, *dest)) {
            return;
        }
        self.path = map.prefer_pavement(
            self.pos,
            *dest,
            d.road / d.speed,
            std::mem::take(&mut self.path),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_field_gun_takes_ten_minutes_to_cover_half_a_kilometre() {
        let gun = catalog()
            .units
            .iter()
            .find(|u| u.id == "sdf_field_gun_heavy_lascannon")
            .unwrap();
        assert!((field_seconds(gun, 500.) - 600.).abs() < 0.001);
    }

    fn tank_near_gate() -> State {
        let mut s = State {
            phase: Phase::Playing,
            credits: [0; 2],
            ..Default::default()
        };
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_bastion_mbt")
            .unwrap();
        let gate = s.map().entries[0][1];
        s.deliveries.push(Delivery {
            gate: 1,
            card,
            pos: gate,
            ..Default::default()
        });
        s.deliver();
        s.units[0].pos[0] += 1800.;
        s
    }

    #[test]
    fn repair_requires_time_for_both_legs_and_service() {
        let mut s = tank_near_gate();
        let mut plan = Plan::default();
        s.units[0].hp *= 0.2;
        // At 50 km/h, 3.6 km and 15 seconds of service take 274.2 seconds.
        s.tick = s.duration() - 274 * HZ;
        assert!(!plan.maintain(&mut s, 0, false));
        s.tick -= HZ;
        assert!(plan.maintain(&mut s, 0, false));
    }

    #[test]
    fn relay_diversion_stays_within_one_minute_of_road_travel() {
        // At 91 km/h the tank can travel just over 1.5 km in a minute.
        for (metres, reachable) in [(1500., true), (1600., false)] {
            let mut s = tank_near_gate();
            let [x, y] = s.units[0].pos;
            let pos = [x - metres, y];
            s.scores[1] = 10;
            s.relay = Some(Relay {
                pos,
                until: 90 * HZ,
                ..Default::default()
            });
            s.bot(0);
            assert_eq!(
                s.units[0].orders.first() == Some(&Action::Move(pos)),
                reachable
            );
        }
    }

    #[test]
    fn bot_reinforcements_take_the_faster_road_and_still_engage() {
        let mut s = State {
            phase: Phase::Playing,
            ..Default::default()
        };
        let card = s.decks[0]
            .cards
            .iter()
            .position(|card| {
                let u = &catalog().units[card.unit];
                u.category == "TNK" && !u.commander
            })
            .unwrap();
        let dest = s.map().zones[5].pos;
        assert!(s.apply(
            0,
            Order::Reinforce(vec![Reinforcement {
                card,
                pos: dest,
                gate: Some(1),
                movement: Travel::Normal,
            }])
        ));
        s.tick = s.deliveries[0].tick;
        s.deliver();
        let tank = &s.units[0];
        let origin = tank.pos;
        let mover = tank.data();
        let map = s.map();
        let direct = map.route(origin, dest, false);
        let quick = map.route_with_field_cost(origin, dest, mover.road / mover.speed);
        assert_ne!(quick, direct);
        s.bot(1);
        assert_eq!(
            s.units[0].path, direct,
            "a human's move route must not change"
        );
        s.bot(0);
        assert_eq!(s.units[0].orders, [Action::Move(dest)]);
        assert_eq!(s.units[0].path, quick, "bot tank ignored the faster road");

        let mut enemy = s.units[0].clone();
        // A rotary tank cannot penetrate another rotary tank.
        enemy.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        enemy.team = 1;
        enemy.owner = 1;
        enemy.id = 2;
        enemy.pos[0] += 100.;
        enemy.stop();
        s.units.push(enemy);
        s.units[0].scan = 0;
        s.step();
        assert_eq!(s.units[0].pos, origin);
        assert_eq!(s.units[0].target, Some(2));
    }

    #[test]
    fn mounted_opening_keeps_escort_orders_on_the_fastest_route() {
        let mut s = State::default();
        s.bot(0);
        s.bot(1);
        s.bot(0);
        s.bot(1);
        let m = s.map();
        let mut checked = [false; 2];
        for u in &s.units {
            if u.can_fly()
                || u.data().weapons.is_empty()
                || u.data().capacity == 0
                || s.passengers(u.id) == 0
            {
                continue;
            }
            let Some(&action) = u.orders.first() else {
                continue;
            };
            let dest = match (u.owner, action) {
                (0, Action::Move(p)) | (1, Action::Fast(p)) => p,
                _ => continue,
            };
            let d = u.data();
            if distance(u.pos, dest) < 2000. {
                continue;
            }
            let quick = m.route_with_field_cost(u.pos, dest, d.road / d.speed);
            if quick == m.route(u.pos, dest, false) {
                continue;
            }
            assert_eq!(u.path, quick, "carrier {} ignored the faster road", d.id);
            checked[u.owner] = true;
        }
        assert_eq!(checked, [true, true]);
    }
}
