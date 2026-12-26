//! Gate-to-target estimates use the mover and its real route. Traffic,
//! fighting and player retasking after dispatch are deliberately excluded.
use super::*;
use catalog::Card;

impl Card {
    pub(super) fn top_speed_mps(self) -> f32 {
        let mover = &catalog().units[self.transport.unwrap_or(self.unit)];
        mover.road_mps().max(mover.field_mps()) * mover.speed_factor(self.veterancy)
    }
}

fn ticks_at_pace(metres: f32, pace: f32, reverse: bool) -> Option<u32> {
    let speed = if reverse { pace * 0.5 } else { pace };
    let ticks = metres / speed * HZ as f32;
    ticks.is_finite().then(|| ticks.ceil() as u32)
}

pub(super) fn travel_ticks(
    map: &maps::Map,
    start: Point,
    end: Point,
    card: Card,
    movement: Travel,
) -> Option<u32> {
    if start == end {
        return Some(0);
    }
    let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
    let pace = mover.road_mps() * mover.speed_factor(card.veterancy);
    let metres = if mover.can_fly() {
        distance(start, end)
    } else {
        if mover.speed <= 0. {
            return None;
        }
        map.reinforcement_cost(
            start,
            end,
            mover.road / mover.speed,
            movement == Travel::Fast,
        )
    };
    ticks_at_pace(metres, pace, movement == Travel::Reverse)
}

// A travel jump replaces the walking route on every landing. Estimate
// unobstructed flight and field pace between launches, including the first
// partial cooldown. Filtered clients do not receive the private landing point.
fn jump_travel_ticks(u: &Unit, goal: Point, now: u32) -> Option<u32> {
    let pace = u.data().field_mps() * u.data().speed_factor(u.veterancy);
    let mut elapsed = u.close.flight_ticks;
    let mut remaining = distance(u.pos, goal) - JUMP_RANGE * elapsed as f32 / JUMP_TICKS as f32;
    let mut wait = u
        .close
        .jump_ready
        .saturating_sub(now.saturating_add(elapsed));
    while remaining > 0. {
        let walk = ticks_at_pace(remaining, pace, false)?;
        if walk <= wait {
            return elapsed.checked_add(walk);
        }
        remaining -= wait as f32 * pace * STEP;
        if remaining < assault::MIN_TRAVEL_JUMP {
            return elapsed.checked_add(walk);
        }
        elapsed += wait + JUMP_TICKS;
        remaining -= JUMP_RANGE;
        wait = JUMP_COOLDOWN - JUMP_TICKS;
    }
    Some(elapsed)
}

impl State {
    /// Time remaining on this order alone. Keep the actual waypoints, including
    /// any road detours, and ignore future combat or traffic delays.
    pub fn remaining_travel_ticks(&self, u: &Unit) -> Option<u32> {
        if !u.present() {
            return None;
        }
        if let Some(&Action::Fast(goal)) = u.orders.first()
            && u.data().jump_pack()
            && (u.close.flight_ticks > 0 || !u.path.is_empty())
        {
            return jump_travel_ticks(u, goal, self.tick);
        }
        if u.path.is_empty() {
            return None;
        }
        let reverse = match u.orders.first()? {
            Action::Move(_) | Action::Fast(_) | Action::UnloadAt(_) => false,
            Action::Reverse(_) => true,
            _ => return None,
        };
        let mover = u.data();
        let metres = if mover.can_fly() {
            std::iter::once(&u.pos)
                .chain(&u.path)
                .zip(&u.path)
                .map(|(&from, &to)| distance(from, to))
                .sum()
        } else if mover.speed > 0. {
            self.map()
                .travel_cost(u.pos, &u.path, mover.road / mover.speed)
        } else {
            return None;
        };
        let pace = mover.road_mps() * mover.speed_factor(u.veterancy);
        let pack = match u.battery.position {
            Emplacement::Fired => u.pack_ticks(),
            Emplacement::Packing(t) => t,
            _ => 0,
        };
        let ticks = ticks_at_pace(metres, pace, reverse)?
            .checked_add(u.landing_ticks)?
            .checked_add(pack)?;
        if u.plane()
            && u.fuel_left(self.tick).saturating_sub(ticks)
                <= mover.flight_reserve_ticks(u.team, *u.path.last()?, self.map().size)
        {
            return None;
        }
        Some(ticks)
    }

    /// Estimated destination tick for a queued reinforcement, including the
    /// gate wait. The delivery's own tick is when it first enters the map.
    pub fn delivery_arrival_tick(&self, d: &Delivery) -> Option<u32> {
        if d.owner >= 2 + self.cpu.len() || self.side(d.owner) != d.team {
            return None;
        }
        let card = *self.account(d.owner).0.cards.get(d.card)?;
        let map = self.map();
        let start = *map.entries[d.team].get(d.gate)?;
        let ticks = travel_ticks(map, start, d.pos, card, d.movement)?;
        let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
        if mover.category == "AIR"
            && mover.fuel_ticks().saturating_sub(ticks)
                <= mover.flight_reserve_ticks(d.team, d.pos, map.size)
        {
            return None;
        }
        d.tick.checked_add(ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plane_eta_requires_enough_fuel_to_return_from_its_destination() {
        let mut s = State {
            phase: Phase::Playing,
            ..Default::default()
        };
        let card = s.decks[1]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "vanguard_talon_strike")
            .unwrap();
        let mut d = Delivery {
            owner: 1,
            team: 1,
            gate: 1,
            movement: Travel::Normal,
            tick: 400 * HZ,
            card,
            pos: s.map().entries[0][1],
            ..Default::default()
        };
        // A fresh jet can reach the far gate. With less fuel remaining
        // the one-way trip still fits, but there is no fuel to return.
        let far_arrival = s.delivery_arrival_tick(&d).unwrap();
        s.tick = d.tick;
        s.deliveries.push(d.clone());
        s.deliver();
        let u = &s.units[0];
        assert_eq!(s.remaining_travel_ticks(u), Some(far_arrival - d.tick));
        s.tick += u.data().fuel_ticks() * 85 / 100 - (far_arrival - d.tick) * 3 / 4;
        assert!(far_arrival - d.tick < u.fuel_left(s.tick));
        assert_eq!(s.remaining_travel_ticks(u), None);

        // At the same fuel level the jet can still reach midfield.
        // Another 100 seconds on station makes even that trip too long.
        d.pos = [0., 0.];
        let arrival = s.delivery_arrival_tick(&d).unwrap();
        let mut u = u.clone();
        u.path = vec![d.pos];
        u.orders = vec![Action::Move(d.pos)];
        assert_eq!(s.remaining_travel_ticks(&u), Some(arrival - d.tick));
        s.tick += 100 * HZ;
        assert_eq!(s.remaining_travel_ticks(&u), None);

        // Even right by its own gate the jet must retain 15% of its tank.
        u.path = vec![[u.pos[0] - 1000., u.pos[1]]];
        u.orders = vec![Action::Move(u.path[0])];
        s.tick = u.born;
        let short = s.remaining_travel_ticks(&u).unwrap();
        s.tick = u.born + 255 * HZ - short;
        assert_eq!(s.remaining_travel_ticks(&u), None);
        s.tick -= 1;
        assert_eq!(s.remaining_travel_ticks(&u), Some(short));
    }

    #[test]
    fn live_estimate_uses_the_current_path_crew_and_speed_including_attack_marches() {
        let mut s = State {
            phase: Phase::Playing,
            ..Default::default()
        };
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_bastion_mbt")
            .unwrap();
        s.decks[0].cards[card].veterancy = 2;
        let dest = s.map().zones[5].pos;
        let d = Delivery {
            card,
            gate: 1,
            movement: Travel::Fast,
            pos: dest,
            ..Default::default()
        };
        let expected = s.delivery_arrival_tick(&d).unwrap();
        s.deliveries.push(d);
        s.deliver();
        let mut u = s.units[0].clone();
        assert_eq!(s.remaining_travel_ticks(&u), Some(expected));
        u.orders = vec![Action::Move(dest)];
        assert_eq!(s.remaining_travel_ticks(&u), Some(expected));
        u.orders = vec![Action::Reverse(dest)];
        assert!(s.remaining_travel_ticks(&u).unwrap().abs_diff(2 * expected) <= 1);
        u.orders = vec![Action::Move(dest)];
        for _ in 0..HZ {
            u.move_tick(s.map(), false);
        }
        assert!(
            s.remaining_travel_ticks(&u)
                .unwrap()
                .abs_diff(expected - HZ)
                < 3
        );
        u.orders = vec![Action::Attack(17)];
        assert_eq!(s.remaining_travel_ticks(&u), None);
        u.orders = vec![Action::Fast(dest)];
        u.path.clear();
        assert_eq!(s.remaining_travel_ticks(&u), None);
    }

    #[test]
    fn gate_and_destination_times_use_the_passengers_actual_carrier_and_order() {
        let mut s = State::default();
        let card = &mut s.decks[0].cards[0];
        card.transport = Some(
            catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_transport_truck")
                .unwrap(),
        );
        card.veterancy = 3;
        let mut d = Delivery {
            gate: 1,
            tick: 17 * HZ,
            movement: Travel::Fast,
            pos: s.map().zones[5].pos,
            ..Default::default()
        };
        let arrival = s.delivery_arrival_tick(&d).unwrap();
        s.phase = Phase::Playing;
        s.tick = d.tick;
        s.deliveries.push(d.clone());
        s.deliver();
        let map = maps::get(s.map_id);
        let truck = &mut s.units[0];
        let mut elapsed = 0;
        while !truck.path.is_empty() && elapsed < 20 * 60 * HZ {
            truck.move_tick(map, false);
            elapsed += 1;
        }
        assert_eq!(truck.pos, d.pos);
        assert!((arrival - d.tick).abs_diff(elapsed) < 2 * HZ);
        d.movement = Travel::Normal;
        let normal = s.delivery_arrival_tick(&d).unwrap() - d.tick;
        assert!(normal > arrival - d.tick);
        d.movement = Travel::Reverse;
        assert!((s.delivery_arrival_tick(&d).unwrap() - d.tick).abs_diff(2 * normal) <= 1);
        d.pos = s.map().entries[0][d.gate];
        assert_eq!(s.delivery_arrival_tick(&d), Some(d.tick));
        d.gate = usize::MAX;
        assert_eq!(s.delivery_arrival_tick(&d), None);
    }

    #[test]
    fn carrier_and_passenger_enter_with_the_purchased_rank() {
        let mut state = State::default();
        let card = &mut state.decks[0].cards[0];
        assert!(card.transport.is_some());
        card.veterancy = 2;
        let mover = &catalog().units[card.transport.unwrap()];
        assert!(card.top_speed_mps() > mover.road_mps());
        state.deliveries.push(Delivery {
            pos: state.map().zones[0].pos,
            ..Default::default()
        });
        state.deliver();
        assert_eq!(state.units.len(), 2);
        assert!(state.units.iter().all(|u| u.veterancy == 2));
    }
}
