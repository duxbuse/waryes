//! Each direction of the authenticated QUIC stream carries length-prefixed
//! frames. A full conquest snapshot can be much larger than a QUIC datagram.
use anyhow::{Result, ensure};
use iroh::endpoint::RecvStream;
use isle_rules::{
    Action, HZ, INCOME, INCOME_TICKS, Order, START_CREDITS, State,
    catalog::{Deck, catalog},
    maps,
};
use serde::{Serialize, de::DeserializeOwned};

pub const MAX_ORDER_BYTES: usize = 16384;
pub const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;

fn packet<T: Serialize>(x: &T, limit: usize) -> Result<Vec<u8>> {
    let data = postcard::to_allocvec(x)?;
    ensure!(data.len() <= limit, "Frame too large");
    let mut packet = Vec::with_capacity(4 + data.len());
    packet.extend_from_slice(&(data.len() as u32).to_le_bytes());
    packet.extend(data);
    Ok(packet)
}
pub async fn receive(rx: &mut RecvStream, limit: usize) -> Result<Vec<u8>> {
    let mut size = [0u8; 4];
    rx.read_exact(&mut size).await?;
    let n = u32::from_le_bytes(size) as usize;
    ensure!(n <= limit, "Oversize data");
    let mut bytes = vec![0; n];
    if n > 0 {
        rx.read_exact(&mut bytes).await?;
    }
    Ok(bytes)
}
pub fn snapshot(state: &State) -> Result<Vec<u8>> {
    packet(state, MAX_SNAPSHOT_BYTES)
}
pub fn order(round: u32, order: Order) -> Result<Vec<u8>> {
    packet(&(round, order), MAX_ORDER_BYTES)
}
fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let (out, rest) = postcard::take_from_bytes(bytes)?;
    ensure!(rest.is_empty(), "Trailing bytes");
    Ok(out)
}
pub fn read_order(bytes: &[u8]) -> Result<(u32, Order)> {
    ensure!(bytes.len() <= MAX_ORDER_BYTES, "Oversize order");
    decode(bytes)
}

fn validate_rosters(s: &State, team: usize) -> Result<u32> {
    ensure!(s.cpu.len() <= 8, "Too many commanders");
    let mut counts = [0; 2];
    let stock = |deck: &Deck| deck.cards.iter().map(|c| c.quantity).sum::<u32>();
    ensure!(s.decks.iter().all(|d| d.validate().is_ok()), "Invalid deck");
    let deck = &s.decks[team];
    let mut max_orders = stock(deck);
    ensure!(
        s.remaining[team].len() == deck.cards.len()
            && s.remaining[team]
                .iter()
                .zip(&deck.cards)
                .all(|(n, c)| *n <= c.quantity),
        "Invalid reserve"
    );
    for c in &s.cpu {
        ensure!(
            c.team < 2 && c.difficulty <= 2 && (c.human || !c.ready) && c.deck.validate().is_ok(),
            "Invalid commander"
        );
        counts[c.team] += 1;
        ensure!(counts[c.team] <= 4, "Too many allies");
        if c.team == team {
            max_orders += stock(&c.deck);
        }
    }
    Ok(max_orders)
}

// A peer receives the guest's projection, including friendly CPU units but
// only its own purchases. No client index may depend on unchecked owner IDs.
pub fn read_snapshot(bytes: &[u8]) -> Result<State> {
    ensure!(bytes.len() <= MAX_SNAPSHOT_BYTES, "Oversize snapshot");
    let s: State = decode(bytes)?;
    ensure!(
        s.map_id < maps::COUNT && s.round > 0 && s.difficulty <= 2,
        "Unknown board"
    );
    let map = s.map();
    ensure!(
        s.zones.len() == map.zones.len()
            && s.buildings.len() == map.buildings.len() + s.defenses.len()
            && s.buildings.iter().all(|hp| hp.is_finite() && *hp >= 0.),
        "Bad geometry"
    );
    ensure!(
        s.tick <= s.duration() && s.winner.is_none_or(|t| t < 2),
        "Bad clock"
    );
    for z in &s.zones {
        ensure!(
            z.owner.is_none_or(|t| t < 2)
                && z.capturing.is_none_or(|t| t < 2)
                && (0.0..=1.0).contains(&z.progress),
            "Invalid control"
        );
    }
    ensure!(
        s.view_team
            .is_none_or(|side| side < 2 && s.cpu.iter().any(|c| c.human && c.team == side)),
        "Invalid guest projection"
    );
    let team = s.team(1);
    let deck = &s.decks[team];
    let max_orders = validate_rosters(&s, team)?;
    let point = |p: &[f32; 2]| p.iter().all(|v| v.is_finite() && v.abs() <= map.size * 0.5);
    ensure!(
        s.defenses.is_empty() || s.tick >= 30 * HZ,
        "Premature field works"
    );
    for (i, defense) in s.defenses.iter().enumerate() {
        ensure!(
            point(&defense.pos)
                && map.walkable(defense.pos)
                && defense.heading.is_finite()
                && s.buildings[map.buildings.len() + i] <= defense.max_hp(),
            "Invalid defensive site"
        );
    }
    ensure!(
        s.credits[team] <= START_CREDITS + INCOME * (s.tick / INCOME_TICKS)
            && s.deliveries.len() <= max_orders as usize,
        "Invalid economy"
    );
    for d in &s.deliveries {
        // The queue is shared with allies at the same gate. Its horizon can
        // extend past the match clock, but never past the entire side's stock.
        ensure!(
            d.team == team
                && d.owner == team
                && d.card < deck.cards.len()
                && d.gate < map.entries[team].len()
                && point(&d.pos)
                && d.tick > s.tick
                && d.tick <= s.tick + 3 * HZ * max_orders,
            "Invalid delivery"
        );
    }
    if let Some(r) = &s.relay {
        let warning = s.regulation() * 3 / 10;
        ensure!(
            point(&r.pos)
                && r.side.is_none_or(|side| side < 2)
                && r.held <= 15 * HZ
                && r.recovered.is_none_or(|n| n <= 30)
                && r.opens == warning + 30 * HZ
                && s.tick >= warning
                && s.tick < r.until
                && r.until <= warning + 95 * HZ
                && r.until > r.opens,
            "Invalid relay"
        );
    }
    let mut last = 0;
    let mut occupancy = vec![(None, 0); s.buildings.len()];
    for u in &s.units {
        let (side, roster) = if u.owner < 2 {
            (u.owner, &s.decks[u.owner])
        } else {
            let cpu = s
                .cpu
                .get(u.owner - 2)
                .ok_or_else(|| anyhow::anyhow!("Unknown owner"))?;
            (cpu.team, &cpu.deck)
        };
        ensure!(
            u.team == side
                && u.id > last
                && u.id < s.next_id
                && u.born <= s.tick
                && u.kind < catalog().units.len()
                && u.hp.is_finite()
                && u.alive()
                && u.heading.is_finite()
                && (0.0..=100.0).contains(&u.morale)
                && (0.0..=100.0).contains(&u.suppression)
                && point(&u.pos)
                && u.path.iter().all(point)
                && u.building.is_none_or(|b| b < s.buildings.len())
                && u.dug_in == u.building.is_some_and(|b| b >= map.buildings.len())
                && u.shot.is_none_or(|(tick, p)| tick <= s.tick && point(&p)),
            "Invalid contact"
        );
        last = u.id;
        if let Some(b) = u.building {
            let site = s
                .building(b)
                .ok_or_else(|| anyhow::anyhow!("Unknown building"))?;
            let (side, count) = &mut occupancy[b];
            ensure!(
                site.hp > 0.
                    && u.mounted.is_none()
                    && *count < site.capacity
                    && *side.get_or_insert(u.team) == u.team,
                "Invalid garrison"
            );
            *count += 1;
        }
        if side == team {
            ensure!(
                roster
                    .cards
                    .get(u.card)
                    .is_some_and(|c| c.unit == u.kind || c.transport == Some(u.kind)),
                "Invalid unit card"
            );
        }
        let slots = &catalog().units[u.kind].weapons;
        ensure!(
            u.ammo.len() <= slots.len() && u.ammo.iter().zip(slots).all(|(n, w)| *n <= w.ammo),
            "Invalid ammo count"
        );
        ensure!(
            u.orders.len() <= 32
                && u.orders.iter().all(|order| match order {
                    Action::Move(p)
                    | Action::Fast(p)
                    | Action::Reverse(p)
                    | Action::AttackMove(p) => point(p),
                    Action::Garrison(b) | Action::AttackBuilding(b) => *b < s.buildings.len(),
                    Action::Mount(id) | Action::Attack(id) => *id > 0 && *id < s.next_id,
                    _ => true,
                }),
            "Invalid planned order"
        );
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::Relay;

    #[test]
    fn drawn_formation_round_trips_as_one_guest_order() {
        let mut s = State::default();
        assert!(s.apply(1, Order::Starter));
        let slots = s
            .units
            .iter()
            .filter(|u| u.mounted.is_none())
            .take(3)
            .enumerate()
            .map(|(i, u)| (u.id, s.map().entries[1][i]))
            .collect::<Vec<_>>();
        assert_eq!(slots.len(), 3);
        let request = Order::Formation {
            movement: isle_rules::Travel::Fast,
            slots: slots.clone(),
        };
        let frame = order(s.round, request.clone()).unwrap();
        let (round, received) = read_order(&frame[4..]).unwrap();
        assert_eq!(round, s.round);
        assert_eq!(received, request);
        assert!(s.apply(1, received));
        let view = s.for_seat(1);
        let decoded = read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap();
        for (id, p) in slots {
            let unit = decoded.units.iter().find(|u| u.id == id).unwrap();
            assert_eq!(unit.orders, [Action::Fast(p)]);
        }
    }

    fn incoming() -> State {
        let mut s = State::default();
        for team in 0..2 {
            assert!(s.add_cpu(team, catalog().starters[team].clone(), 1));
        }
        for team in 0..2 {
            assert!(s.apply(team, Order::Ready));
        }
        let p = s.map().zones[0].pos;
        assert!(s.apply(1, Order::Buy { card: 0, pos: p }));
        s.for_seat(1)
    }

    fn rejects(input: &State, change: impl FnOnce(&mut State)) {
        let mut invalid = input.clone();
        change(&mut invalid);
        assert!(read_snapshot(&snapshot(&invalid).unwrap()[4..]).is_err());
    }

    #[test]
    fn five_per_side_opening_round_trips_the_guest_projection() {
        let mut s = State::default();
        for team in 0..2 {
            for i in 0..4 {
                assert!(s.add_cpu(team, catalog().starters[team * 4 + i].clone(), i % 3));
            }
        }
        for seat in 0..2 {
            s.bot(seat);
        }
        for seat in 0..2 {
            s.bot(seat);
        }
        s.step();
        let view = s.for_seat(1);
        assert!(view.units.iter().any(|u| !u.path.is_empty()));
        let msg = snapshot(&view).unwrap();
        assert_eq!(read_snapshot(&msg[4..]).unwrap(), view);
    }

    #[test]
    #[ignore = "plays a complete guest stream and checks the rematch"]
    fn replays_match_snapshots_and_second_round() {
        use isle_rules::Phase;
        let mut s = State::default();
        for seat in 0..2 {
            s.bot(seat);
        }
        while s.phase == Phase::Playing {
            for seat in 0..2 {
                s.bot(seat);
            }
            s.step();
            if s.tick.is_multiple_of(HZ) {
                let view = s.for_seat(1);
                assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
            }
        }
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Rematch));
        }
        for seat in 0..2 {
            s.bot(seat);
        }
        let view = s.for_seat(1);
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
    }

    #[test]
    fn validates_commander_metadata_before_accessing_cards() {
        let s = incoming();
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.cpu[0].team = 2);
        rejects(&s, |s| s.cpu[0].difficulty = 3);
        rejects(&s, |s| s.cpu[0].deck.division = usize::MAX);
        rejects(&s, |s| s.cpu = vec![s.cpu[0].clone(); 5]);
        rejects(&s, |s| s.units[0].owner = usize::MAX);
        rejects(&s, |s| s.units[0].owner = 0);
        rejects(&s, |s| s.units[0].card = usize::MAX);
        rejects(&s, |s| s.units[1].id = s.units[0].id);
    }

    #[test]
    fn guest_views_round_trip_after_independent_deployment_and_side_swap() {
        let mut s = State::default();
        for seat in 2..10 {
            assert!(s.add_guest(seat % 2, catalog().starters[seat - 2].clone()));
        }
        for _ in 0..2 {
            for seat in s.human_seats() {
                assert!(s.apply(seat, Order::Group(0)));
                assert!(s.apply(seat, Order::Ready));
            }
            for seat in s.human_seats() {
                let pos = s.map().zones[0].pos;
                assert!(s.apply(seat, Order::Buy { card: 0, pos }));
            }
            for seat in 1..10 {
                let view = s.for_seat(seat);
                let guest = read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap();
                assert_eq!(guest.team(1), s.team(seat));
                assert_eq!(guest.human_seats(), s.human_seats());
                assert_eq!(guest.deliveries.len(), 1);
                assert_eq!(guest.deliveries[0].owner, s.team(seat));
                assert_eq!(guest, view);
            }
            assert!(s.apply(9, Order::Forfeit));
            for seat in s.human_seats() {
                assert!(s.apply(seat, Order::Rematch));
            }
        }
    }

    #[test]
    fn rejects_a_projection_without_an_authorized_extra_seat() {
        let s = incoming();
        rejects(&s, |s| s.view_team = Some(0));
        rejects(&s, |s| s.view_team = Some(usize::MAX));
        rejects(&s, |s| s.cpu[0].ready = true);
    }

    #[test]
    fn validates_pending_entrances_and_points() {
        let s = incoming();
        rejects(&s, |s| s.deliveries[0].gate = usize::MAX);
        rejects(&s, |s| s.deliveries[0].tick = u32::MAX);
        rejects(&s, |s| s.deliveries[0].card = usize::MAX);
        rejects(&s, |s| s.deliveries[0].owner = 0);
        rejects(&s, |s| s.deliveries[0].tick = 0);
        rejects(&s, |s| s.deliveries[0].pos = [f32::NAN, 0.]);
        rejects(&s, |s| {
            s.units[0].orders.push(Action::Move([0., f32::INFINITY]))
        });
        rejects(&s, |s| s.units[0].orders.push(Action::Garrison(usize::MAX)));
        rejects(&s, |s| s.units[0].pos = [s.map().size, 0.]);
        rejects(&s, |s| s.units[0].ammo = vec![u32::MAX; 2]);
        rejects(&s, |s| s.zones[0].progress = 1.5);
        rejects(&s, |s| s.buildings[0] = f32::NAN);
    }

    #[test]
    fn validates_new_cover_occupants_and_geometry() {
        let mut s = State::default();
        let pos = s.map().entries[1][1];
        assert!(s.apply(1, Order::Buy { card: 0, pos }));
        s.apply(0, Order::Ready);
        s.apply(1, Order::Ready);
        for (i, action) in [(0, Action::Unload), (1, Action::DigIn)] {
            assert!(s.apply(
                1,
                Order::Command {
                    ids: vec![s.units[i].id],
                    action,
                    queue: false
                }
            ));
        }
        for _ in 0..30 * HZ {
            s.step();
        }
        let mut view = s.for_seat(1);
        let id = view.units[1].building.unwrap();
        view.units[0].orders.push(Action::AttackBuilding(id));
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| s.defenses[0].heading = f32::NAN);
        rejects(&view, |s| s.defenses[0].pos[1] = f32::INFINITY);
        rejects(&view, |s| s.defenses.clear());
        rejects(&view, |s| s.buildings[id] = 0.);
        rejects(&view, |s| s.buildings[id] = 900.);
        rejects(&view, |s| s.units[1].dug_in = false);
    }

    #[test]
    fn validates_relay_timer_and_participants() {
        let mut s = incoming();
        s.deliveries.clear();
        s.tick = s.regulation() * 3 / 10;
        s.relay = Some(Relay {
            pos: [0., 0.],
            opens: s.tick + 30 * HZ,
            until: s.tick + 90 * HZ,
            ..Default::default()
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.relay.as_mut().unwrap().pos[1] = f32::NAN);
        rejects(&s, |s| s.relay.as_mut().unwrap().side = Some(2));
        rejects(&s, |s| s.relay.as_mut().unwrap().held = 16 * HZ);
        rejects(&s, |s| s.relay.as_mut().unwrap().recovered = Some(31));
        rejects(&s, |s| s.relay.as_mut().unwrap().until = 0);
    }
    #[test]
    fn rejects_invalid_map_and_unit_indices() {
        let mut s = State::default().for_seat(1);
        let raw = snapshot(&s).unwrap();
        assert_eq!(read_snapshot(&raw[4..]).unwrap(), s);
        s.map_id = maps::COUNT;
        assert!(read_snapshot(&snapshot(&s).unwrap()[4..]).is_err());
        s.map_id = 0;
        s.units.push(isle_rules::Unit {
            kind: usize::MAX,
            ..Default::default()
        });
        assert!(read_snapshot(&snapshot(&s).unwrap()[4..]).is_err());
    }
    #[test]
    fn every_starter_fits_the_stream_and_round_trips() {
        for deck in &catalog().starters {
            let req = Order::Deck(deck.clone());
            let body = order(9, req.clone()).unwrap();
            assert_eq!(read_order(&body[4..]).unwrap(), (9, req));
        }
    }
}
