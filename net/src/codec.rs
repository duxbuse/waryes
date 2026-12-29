//! Each direction of the authenticated QUIC stream carries length-prefixed
//! frames. A full conquest snapshot can be much larger than a QUIC datagram.
use super::Receipts;
use anyhow::{Result, ensure};
use iroh::endpoint::RecvStream;
use isle_rules::{
    AIRWING_LIMIT, Action, Aircraft, DIG_IN_TICKS, HZ, Order, State, Unit, Wreck,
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
#[cfg(test)]
pub fn snapshot(state: &State) -> Result<Vec<u8>> {
    view(state.clone(), &Receipts::default())
}
pub fn view(mut state: State, receipts: &Receipts) -> Result<Vec<u8>> {
    // Transmit changes relative to the atlas, never to a previous packet.
    // A skipped snapshot or reconnect therefore needs no catch-up stream.
    let mut damaged = Vec::new();
    if state.map_id < maps::COUNT {
        let intact = State::initial_buildings(state.map_id);
        if state.buildings.len() >= intact.len() {
            for (i, (hp, base)) in state
                .buildings
                .drain(..intact.len())
                .zip(intact)
                .enumerate()
            {
                if hp != *base {
                    damaged.push((i, hp));
                }
            }
        }
    }
    packet(&(state, receipts, damaged), MAX_SNAPSHOT_BYTES)
}
pub fn order(round: u32, id: u64, order: Order) -> Result<Vec<u8>> {
    packet(&(round, id, order), MAX_ORDER_BYTES)
}
fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let (out, rest) = postcard::take_from_bytes(bytes)?;
    ensure!(rest.is_empty(), "Trailing bytes");
    Ok(out)
}
pub fn read_order(bytes: &[u8]) -> Result<(u32, u64, Order)> {
    ensure!(bytes.len() <= MAX_ORDER_BYTES, "Oversize order");
    decode(bytes)
}

fn validate_rosters(s: &State, team: usize) -> Result<u32> {
    ensure!(
        s.cpu.len() <= isle_rules::PLAYER_LIMIT - s.decks.len(),
        "Too many commanders"
    );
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
            c.team < 2
                && c.difficulty < isle_rules::DIFFICULTIES.len()
                && (c.human || !c.ready)
                && c.deck.validate().is_ok(),
            "Invalid commander"
        );
        counts[c.team] += 1;
        ensure!(counts[c.team] < isle_rules::TEAM_LIMIT, "Too many allies");
        if c.team == team {
            max_orders += stock(&c.deck);
        }
    }
    Ok(max_orders)
}

fn validate_airwing(s: &State, team: usize) -> Result<()> {
    let deck = &s.decks[team];
    let is_plane = |card: usize| {
        deck.cards
            .get(card)
            .is_some_and(|c| catalog().units[c.unit].category == "AIR")
    };
    let mut occupied = [false; AIRWING_LIMIT];
    for slot in s.air_slots(team) {
        ensure!(
            slot < AIRWING_LIMIT && !occupied[slot],
            "Invalid Airwing slot"
        );
        occupied[slot] = true;
    }
    let mut purchased = deck
        .cards
        .iter()
        .zip(&s.remaining[team])
        .map(|(c, &n)| c.quantity - n)
        .collect::<Vec<_>>();
    let mut claim = |card: usize| -> Result<()> {
        ensure!(
            is_plane(card) && purchased[card] > 0,
            "Invalid aircraft card"
        );
        purchased[card] -= 1;
        Ok(())
    };
    for (i, a) in s.hangar.iter().enumerate() {
        ensure!(
            a.owner == team
                && a.id > 0
                && a.id < s.next_id
                && a.ready <= s.tick + Aircraft::max_service_ticks()
                && a.service_until.iter().all(|&end| end <= a.ready)
                && a.crew.veterancy <= isle_rules::catalog::MAX_VETERANCY
                && !s.hangar[..i].iter().any(|b| b.id == a.id)
                && !s.units.iter().any(|u| u.id == a.id),
            "Invalid off-map aircraft"
        );
        claim(a.card)?;
    }
    for d in &s.deliveries {
        ensure!(
            d.crew.is_some() == is_plane(d.card),
            "Invalid aircraft delivery"
        );
        if let Some(c) = d.crew {
            ensure!(
                c.veterancy <= isle_rules::catalog::MAX_VETERANCY,
                "Invalid crew"
            );
            claim(d.card)?;
        }
    }
    for u in &s.units {
        ensure!(
            u.air_slot.is_some() == (u.owner == team && u.plane()),
            "Invalid flying aircraft"
        );
        if u.air_slot.is_some() {
            claim(u.card)?;
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn read_snapshot(bytes: &[u8]) -> Result<State> {
    Ok(read_view(bytes)?.0)
}
fn validate_combat(s: &State, point: impl Fn(&[f32; 2]) -> bool) -> Result<()> {
    use isle_rules::{AircraftFall, COMBAT_WINDOW, CombatUnit, MAX_COMBAT_EVENTS, Outcome};
    ensure!(
        s.combat.len() <= MAX_COMBAT_EVENTS,
        "Too many combat events"
    );
    ensure!(
        s.smoke.iter().all(|c| c.team < 2
            && point(&c.pos)
            && c.start <= s.tick
            && s.tick < c.end
            && c.matches_profile())
            && s.canisters.iter().all(|c| c.team < 2
                && point(&c.pos)
                && point(&c.origin)
                && c.launched <= s.tick
                && s.tick < c.landing
                && c.landing - c.launched == isle_rules::SmokeCanister::flight_ticks(c.grenade)),
        "Invalid smoke"
    );
    ensure!(
        s.shells.len() <= MAX_COMBAT_EVENTS
            && s.shells.iter().all(|shell| {
                let [x, y, z] = shell.position;
                let norm = shell.direction.iter().map(|v| v * v).sum::<f32>();
                point(&[x, z]) && y.abs() <= s.map().size && (norm - 1.).abs() < 0.001
            }),
        "Invalid shell sighting"
    );
    ensure!(
        s.guidance.len() <= MAX_COMBAT_EVENTS
            && s.guidance.iter().all(|(id, aim)| *id > 0 && point(aim))
            && s.guidance.windows(2).all(|pair| pair[0].0 < pair[1].0),
        "Invalid missile correction"
    );
    ensure!(
        s.flares.len() <= MAX_COMBAT_EVENTS
            && s.flares.iter().all(|f| {
                f.tick <= s.tick
                    && s.tick - f.tick < isle_rules::FlareBurst::DURATION
                    && point(&f.origin)
                    && f.heading.is_finite()
                    && catalog().units.get(f.kind).is_some_and(|d| d.can_fly())
            }),
        "Invalid flare burst"
    );
    if !s.falls.is_empty() {
        // Match the displacement bound in Traffic::record_motion. A wreck
        // may coast beyond the map, but must have started on the board.
        let speed = catalog()
            .units
            .iter()
            .filter(|data| data.can_fly())
            .map(|data| data.road_mps().max(data.field_mps()))
            .fold(0., f32::max)
            * 1.5
            + 1.;
        ensure!(
            s.falls.len() <= MAX_COMBAT_EVENTS
                && s.falls.iter().enumerate().all(|(i, f)| {
                    f.id > 0
                        && f.id < s.next_id
                        && !s.falls[..i].iter().any(|old| old.id == f.id)
                        && point(&f.origin)
                        && f.start <= s.tick
                        && f.start < f.landing
                        && s.tick.saturating_sub(f.landing) < COMBAT_WINDOW
                        && f.height > 0.
                        && f.height <= 64.
                        && f.velocity[0].hypot(f.velocity[1]) <= speed
                        && AircraftFall::new(f.id, f.start, f.origin, f.velocity, f.height).landing
                            == f.landing
                }),
            "Invalid aircraft fall"
        );
    }
    // A snapshot may legitimately no longer contain the victim or the gun.
    let valid = |u: CombatUnit| {
        u.id > 0
            && u.id < s.next_id
            && u.owner < 2 + s.cpu.len()
            && point(&u.pos)
            && catalog().units.get(u.kind).is_some_and(|kind| {
                u.airborne == kind.can_fly() || !u.airborne && kind.commander && kind.helicopter
            })
    };
    let (mut last_id, mut last_tick) = (0, 0);
    for e in &s.combat {
        ensure!(
            e.id > last_id
                && e.tick >= last_tick
                && e.tick <= s.tick
                && s.tick - e.tick < COMBAT_WINDOW
                && (e.source.is_some() || e.impact.is_some()),
            "Invalid combat event"
        );
        if let Some(launch) = e.source {
            ensure!(
                valid(launch.unit) && launch.slot < catalog().units[launch.unit.kind].weapons.len(),
                "Invalid launch"
            );
            use isle_rules::ShotStage;
            match launch.stage {
                ShotStage::Flying {
                    aim,
                    target,
                    landing,
                } => {
                    ensure!(
                        e.impact.is_none()
                            && point(&aim)
                            && target.is_none_or(valid)
                            && landing > e.tick
                            && landing - e.tick
                                <= isle_rules::Projectile::direct(
                                    &catalog().units[launch.unit.kind].weapons[launch.slot].id
                                )
                                .ticks(f32::INFINITY),
                        "Invalid direct flight"
                    );
                }
                ShotStage::Landed => ensure!(e.impact.is_some(), "Missing projectile impact"),
                ShotStage::Instant => {}
            }
        }
        if let Some(hit) = e.impact {
            ensure!(
                point(&hit.pos)
                    && match (hit.outcome, hit.unit) {
                        (Outcome::Crash { radius }, unit) => {
                            e.source.is_none() && unit.is_none() && radius == AircraftFall::RADIUS
                        }
                        (Outcome::Detonation { kind, radius }, unit) =>
                            e.source.is_none()
                                && unit.is_none()
                                && catalog().units.iter().flat_map(|u| &u.weapons).any(|w| {
                                    w.artillery.is_some_and(|a| a.blast_radius == radius)
                                        && isle_rules::ShellKind::from_weapon(&w.id) == Some(kind)
                                }),
                        (outcome, Some(u)) =>
                            valid(u) && hit.pos == u.pos && outcome != Outcome::StructureHit,
                        (outcome, None) => matches!(
                            outcome,
                            Outcome::Miss | Outcome::StructureHit | Outcome::Destroyed
                        ),
                    },
                "Invalid impact"
            );
        }
        (last_id, last_tick) = (e.id, e.tick);
    }
    Ok(())
}

fn validate_fire_control(s: &State, u: &Unit, team: usize) -> Result<()> {
    ensure!(
        !u.auto_smoke_disabled || (u.owner == team && u.has_launcher()),
        "Invalid automatic smoke setting"
    );
    ensure!(
        !(u.flares_spent || u.auto_evade_disabled) || (u.owner == team && u.can_fly()),
        "Invalid aircraft countermeasures"
    );
    if u.owner != team {
        ensure!(
            u.weapons.is_empty()
                && u.timers.is_empty()
                && u.target.is_none()
                && u.aim == 0
                && u.battery == Default::default(),
            "Unexpected private weapon data"
        );
        return Ok(());
    }
    if u.battery != Default::default() {
        use isle_rules::Emplacement;
        let ground = matches!(u.orders.first(), Some(Action::AttackGround(_)));
        // A shell can earn a promotion after packing has already started.
        // The remaining clock can still exceed the newly promoted crew's time.
        let timing = catalog().units[u.kind]
            .deployment
            .ok_or_else(|| anyhow::anyhow!("Unexpected artillery state"))?;
        let valid_timer = |ticks: u32, seconds: f32| {
            (1..=isle_rules::catalog::crew_ticks(seconds, 0)).contains(&ticks)
        };
        ensure!(
            (!u.battery.counter_battery || u.can_counter_battery())
                && (!u.battery.automatic || ground && u.battery.counter_battery)
                && (u.battery.rounds == 0 || ground && u.battery.rounds < u.volley_size())
                && match u.battery.position {
                    Emplacement::Packing(t) => valid_timer(t, timing.pack),
                    Emplacement::SettingUp(t) => valid_timer(t, timing.setup),
                    Emplacement::Ready | Emplacement::Fired => true,
                },
            "Invalid artillery state"
        );
    }
    let slots = &catalog().units[u.kind].weapons;
    // Cooldowns can cross zero by a fraction of one tick.
    ensure!(
        u.timers.len() <= slots.len()
            && u.timers
                .iter()
                .all(|&t| t.is_finite() && t >= -1. / HZ as f32),
        "Invalid weapon timers"
    );
    let contact = |id| {
        s.units
            .binary_search_by_key(&id, |v| v.id)
            .is_ok_and(|i| s.units[i].team != team)
    };
    ensure!(
        u.target.is_none_or(contact)
            && u.weapons.len() <= slots.len()
            && u.weapons.iter().zip(slots).all(|(state, w)| {
                state.target.is_none_or(contact)
                    && state
                        .bearing
                        .is_none_or(|angle| w.turret && angle.is_finite())
                    && state.left <= state.total
                    && state.total <= w.burst_size()
                    && state.aim <= s.duration()
                    && state.required <= s.duration()
            }),
        "Invalid weapon state"
    );
    Ok(())
}

// A peer receives the guest's projection, including friendly CPU units but
// only its own purchases. No client index may depend on unchecked owner IDs.
pub fn read_view(bytes: &[u8]) -> Result<(State, Receipts)> {
    ensure!(bytes.len() <= MAX_SNAPSHOT_BYTES, "Oversize snapshot");
    let (mut s, receipts, damaged): (State, Receipts, Vec<(usize, f32)>) = decode(bytes)?;
    ensure!(
        receipts.present.len() <= isle_rules::PLAYER_LIMIT
            && receipts
                .present
                .iter()
                .all(|&id| id < isle_rules::PLAYER_LIMIT)
            && receipts.present.windows(2).all(|pair| pair[0] < pair[1])
            && receipts.peers.len() < isle_rules::PLAYER_LIMIT
            && receipts.peers.iter().all(|&(id, _, down, up)| id > 0
                && id < isle_rules::PLAYER_LIMIT
                && down <= 1000
                && up.is_none_or(|loss| loss <= 1000))
            && receipts.groups.len() <= 64
            && receipts
                .groups
                .iter()
                .all(|&(ticket, n)| (2..=MAX_ORDER_BYTES).contains(&n)
                    && receipts.result(ticket) == Some(true)),
        "Invalid group receipt"
    );
    ensure!(
        s.map_id < maps::COUNT && s.round > 0 && s.difficulty < isle_rules::DIFFICULTIES.len(),
        "Unknown board"
    );
    let possible_pulls =
        s.tick.saturating_sub(isle_rules::RELAY_HOLD_TICKS) / isle_rules::RELAY_INTERVAL_TICKS;
    ensure!(
        u32::from(s.zone_shift.unsigned_abs())
            <= possible_pulls.min(isle_rules::MAX_RELAY_SHIFTS as u32),
        "Invalid zone shift"
    );
    let board = maps::get(s.map_id);
    ensure!(
        s.terrain.craters().iter().all(|hole| hole.radius > 0.
            && hole.radius <= maps::Crater::MAX_RADIUS
            && board.ground(hole.pos)
            && board.shore(hole.pos) >= 0.),
        "Invalid crater"
    );
    let map = &s.map().clone();
    ensure!(s.buildings.len() == s.defenses.len(), "Invalid field works");
    let intact = State::initial_buildings(s.map_id);
    let mut buildings = intact.to_vec();
    let mut next = 0;
    for (id, hp) in damaged {
        ensure!(
            id >= next && id < buildings.len() && hp <= buildings[id],
            "Invalid roof integrity"
        );
        buildings[id] = hp;
        next = id + 1;
    }
    // Only authored roofs have wall damage. Allow for rounding when
    // accumulating individual hits separately from remaining integrity.
    for (&id, sides) in &s.building_damage {
        let total = sides.iter().sum::<f32>();
        ensure!(
            id < intact.len()
                && buildings[id] < intact[id]
                && sides.iter().all(|&points| points >= 0.)
                && total > 0.
                && total <= intact[id] - buildings[id] + 0.05,
            "Invalid wall damage"
        );
    }
    buildings.append(&mut s.buildings);
    s.buildings = buildings;
    ensure!(
        s.zones.len() == map.zones.len()
            && s.buildings.len() == map.site_count() + s.defenses.len()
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
    // A guest's own commander occupies the primary slot in its projection.
    let allied_player = |owner: usize| {
        owner == team
            || owner >= 2
                && s.cpu
                    .get(owner - 2)
                    .is_some_and(|c| c.human && c.team == team)
    };
    ensure!(
        s.pings.len() <= isle_rules::TEAM_LIMIT
            && s.pings.iter().enumerate().all(|(i, p)| {
                s.phase != isle_rules::Phase::Finished
                    && allied_player(p.owner)
                    && p.sender < s.cpu.len() + 2
                    && (receipts.present.is_empty() || receipts.present.contains(&p.sender))
                    && point(&p.pos)
                    && p.age < isle_rules::PING_TICKS
                    && !s.pings[..i]
                        .iter()
                        .any(|other| other.owner == p.owner || other.sender == p.sender)
            }),
        "Invalid team ping"
    );
    validate_combat(&s, point)?;
    ensure!(
        s.defenses.is_empty() || s.tick >= DIG_IN_TICKS,
        "Premature field works"
    );
    for (i, defense) in s.defenses.iter().enumerate() {
        ensure!(
            point(&defense.pos)
                && map.walkable(defense.pos)
                && defense.heading.is_finite()
                && s.buildings[map.site_count() + i] <= defense.max_hp(),
            "Invalid defensive site"
        );
    }
    ensure!(
        s.credits[team] <= s.credits_issued() && s.deliveries.len() <= max_orders as usize,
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
                && d.tick <= s.tick + isle_rules::DELIVERY_DELAY_TICKS * max_orders,
            "Invalid delivery"
        );
    }
    if let Some(r) = &s.relay {
        let opening = r.opens / isle_rules::RELAY_INTERVAL_TICKS;
        ensure!(
            point(&r.pos)
                && r.side.is_none_or(|side| side < 2)
                && r.beneficiary.is_none_or(|team| team < 2)
                && r.opens > 0
                && r.opens < s.regulation()
                && r.opens.is_multiple_of(isle_rules::RELAY_INTERVAL_TICKS)
                && s.tick >= r.opens - isle_rules::RELAY_WARNING_TICKS
                && s.tick < r.until
                && r.held <= isle_rules::RELAY_HOLD_TICKS
                && r.held <= s.tick.saturating_sub(r.opens)
                && r.resolved == (r.held == isle_rules::RELAY_HOLD_TICKS)
                && (!r.resolved || r.side.is_some())
                && (r.resolved || r.until == r.opens + isle_rules::RELAY_OPEN_TICKS)
                && (!r.resolved
                    || (r.opens + isle_rules::RELAY_HOLD_TICKS
                        ..=s.tick.min(r.opens + isle_rules::RELAY_OPEN_TICKS))
                        .contains(&r.until.saturating_sub(r.result_ticks()))),
            "Invalid relay"
        );
        // Roll back this result to bound the number of earlier pulls.
        let delta = match r.pulling_team() {
            Some(0) => -1,
            Some(_) => 1,
            None => 0,
        };
        ensure!(
            u32::from((s.zone_shift - delta).unsigned_abs()) < opening,
            "Invalid prior zone shift"
        );
    }
    let mut last = 0;
    let mut occupancy = vec![[0; 2]; s.buildings.len()];
    let mut boarders = vec![false; s.buildings.len()];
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
                && u.veterancy <= isle_rules::catalog::MAX_VETERANCY
                && u.kind < catalog().units.len()
                && (u.landing_ticks == 0
                    || (u.landing_ticks <= isle_rules::LANDING_TICKS
                        && catalog().units[u.kind].helicopter
                        && catalog().units[u.kind].commander
                        && map.walkable(u.pos)))
                && u.hp.is_finite()
                && u.alive()
                && u.heading.is_finite()
                && u.drive_speed.is_finite()
                && u.drive_speed >= 0.
                && (0.0..=isle_rules::Unit::MAX_MORALE).contains(&u.morale)
                && point(&u.pos)
                && u.path.iter().all(point)
                && u.building.is_none_or(|b| b < s.buildings.len())
                && u.dug_in == u.building.is_some_and(|b| b >= map.site_count())
                && u.shot.is_none_or(|(tick, p)| tick <= s.tick && point(&p)),
            "Invalid contact"
        );
        last = u.id;
        let c = &u.close;
        // A guest may not yet know about a cleared tree. Validate the ground
        // and squad radius without reconstructing the host's cover choices.
        ensure!(
            u.shelter.is_empty()
                || u.mounted.is_none()
                    && u.building.is_none()
                    && c.flight_ticks == 0
                    && u.shelter.len() == u.soldier_count()
                    && u.shelter.iter().all(|p| {
                        (!p.low || p.cover.is_some())
                            && map.ground(p.pos)
                            && (p.pos[0] - u.pos[0]).hypot(p.pos[1] - u.pos[1])
                                <= isle_rules::SHELTER_RANGE
                    }),
            "Invalid infantry cover"
        );
        ensure!(
            c.planting < isle_rules::PLANT_TICKS
                && (c.planting == 0 || u.owner == team && u.sticky_ammo() > 0)
                && (c.fuse == 0
                    || u.vehicle_target()
                        && c.fuse > s.tick
                        && c.fuse <= s.tick.saturating_add(isle_rules::STICKY_FUSE_TICKS))
                && (c.flight_ticks == 0
                    || catalog().units[u.kind].jump_pack()
                        && u.building.is_none()
                        && u.mounted.is_none()
                        && c.flight_ticks <= isle_rules::JUMP_TICKS)
                && (c.jump_ready == 0
                    || u.owner == team
                        && catalog().units[u.kind].jump_pack()
                        && c.jump_ready <= s.tick.saturating_add(isle_rules::JUMP_COOLDOWN)),
            "Invalid assault state"
        );
        if let Some(b) = u.building {
            let site = s
                .building(b)
                .ok_or_else(|| anyhow::anyhow!("Unknown building"))?;
            let count = &mut occupancy[b][side];
            boarders[b] |= catalog().units[u.kind].jump_pack() && !site.defensive;
            ensure!(
                site.hp > 0.
                    && u.mounted.is_none()
                    && *count < site.capacity
                    && u.infantry_target()
                    && !catalog().units[u.kind].assault_bike(),
                "Invalid garrison"
            );
            *count += 1;
        }
        if u.train() {
            ensure!(
                isle_rules::freight_line(s.map_id, u.team).is_some_and(|line| {
                    let [x, y] = line.pose(line.distance_along(u.pos)).0;
                    (x - u.pos[0]).hypot(y - u.pos[1]) < 0.1
                }) && u.mounted.is_none()
                    && u.building.is_none()
                    && u.orders.is_empty()
                    && u.path.is_empty()
                    && u.card == 0
                    && u.hp <= catalog().units[u.kind].hp,
                "Invalid locomotive"
            );
        } else if side == team {
            ensure!(
                roster
                    .cards
                    .get(u.card)
                    .is_some_and(|c| c.unit == u.kind || c.transport == Some(u.kind)),
                "Invalid unit card"
            );
        }
        ensure!(
            u.supply_points <= catalog().units[u.kind].supply_capacity
                && u.refill_ticks < isle_rules::SUPPLY_SERVICE_TICKS
                && u.smoke_service < isle_rules::SUPPLY_SERVICE_TICKS
                && (side == team
                    || u.supply_points == 0 && u.refill_ticks == 0 && u.smoke_service == 0)
                && (!u.auto_refill || u.owner == team && catalog().units[u.kind].mobile_supply()),
            "Invalid supply stock"
        );
        let slots = &catalog().units[u.kind].weapons;
        ensure!(
            u.ammo.len() <= slots.len() && u.ammo.iter().zip(slots).all(|(n, w)| *n <= w.ammo),
            "Invalid ammo count"
        );
        validate_fire_control(&s, u, team)?;
        ensure!(
            u.orders.len() <= isle_rules::MAX_ORDERS
                && u.orders.iter().all(|order| match order {
                    Action::CounterBattery(_)
                    | Action::AutoRefill(_)
                    | Action::AutoSmoke(_)
                    | Action::AutoEvade(_)
                    | Action::Flares => false,
                    Action::Refill => catalog().units[u.kind].mobile_supply(),
                    Action::Refilling { fob, home } =>
                        catalog().units[u.kind].mobile_supply()
                            && *fob > 0
                            && *fob < s.next_id
                            && point(home),
                    Action::FaceDefense(a) | Action::Face(isle_rules::Facing::Heading(a)) =>
                        a.is_finite(),
                    Action::Face(isle_rules::Facing::Towards(p)) => point(p),
                    Action::UnloadAt(p)
                    | Action::Reposition(p)
                    | Action::AttackGround(p)
                    | Action::FireAfterUnload(p)
                    | Action::SmokeShell(p)
                    | Action::SmokeGrenade(p)
                    | Action::Move(p)
                    | Action::Fast(p)
                    | Action::Reverse(p) => point(p),
                    Action::Garrison(b) | Action::AttackBuilding(b) => *b < s.buildings.len(),
                    Action::Mount(id)
                    | Action::Pickup(id)
                    | Action::Attack(id)
                    | Action::Resupply(id) => {
                        *id > 0 && *id < s.next_id
                    }
                    _ => true,
                }),
            "Invalid planned order"
        );
    }
    // Wrecks persist long after the combat report expires. Check each hull
    // independently, including on the first snapshot after reconnecting.
    let mut wreck_ids = std::collections::HashSet::with_capacity(s.wrecks.len());
    for w in &s.wrecks {
        ensure!(
            w.id > 0
                && w.id < s.next_id
                && wreck_ids.insert(w.id)
                && s.units.binary_search_by_key(&w.id, |u| u.id).is_err()
                && catalog()
                    .units
                    .get(w.kind)
                    .is_some_and(|d| d.leaves_wreck())
                && map.ground(w.pos)
                && w.heading.is_finite()
                && w.turret.is_finite()
                && w.hp > 0.
                && w.hp <= Wreck::MAX_HP
                && w.tick <= s.tick,
            "Invalid ground wreck"
        );
    }
    for gun in s.units.iter().filter(|u| u.hitched()) {
        let id = gun.mounted.expect("hitched gun");
        ensure!(
            s.units.binary_search_by_key(&id, |u| u.id).is_ok_and(|i| {
                let truck = &s.units[i];
                truck.owner == gun.owner
                    && truck.present()
                    && !truck.can_fly()
                    && catalog().units[truck.kind].capacity > 0
            }),
            "Invalid tow vehicle"
        );
    }
    ensure!(s.trains.len() <= 1, "Unexpected private rail manifest");
    if let Some(t) = s.trains.first() {
        let line = isle_rules::freight_line(s.map_id, team)
            .ok_or_else(|| anyhow::anyhow!("Unknown rail line"))?;
        ensure!(
            t.team == team
                && t.owner == team
                && t.depart.is_none_or(|tick| tick <= s.tick)
                && (t.depart.is_some()
                    || (t.station.is_some()
                        && t.metres == 0.
                        && !t.cargo.is_empty()
                        && t.unload_at.is_none()))
                && t.metres.is_finite()
                && (0.0..=line.stops.last().unwrap().metres).contains(&t.metres)
                && t.station.is_none_or(|i| i < line.stops.len())
                && t.wrecked_wagons <= isle_rules::TRAIN_CAPACITY
                && (!t.derailed() || t.cargo.is_empty())
                && t.unload_at
                    .is_none_or(|until| until <= s.tick + isle_rules::TRAIN_UNLOAD)
                && t.cargo.len() <= isle_rules::TRAIN_CAPACITY
                && t.cargo.iter().all(|d| d.owner == team
                    && d.team == team
                    && d.crew.is_none()
                    && d.gate < map.entries[team].len()
                    && point(&d.pos)
                    && deck.cards.get(d.card).is_some_and(|c| c.rail_eligible()))
                && t.engine.is_some() == (t.depart.is_some() && !t.cargo.is_empty())
                && t.engine.is_none_or(|id| s
                    .units
                    .iter()
                    .any(|u| u.id == id && u.owner == team && u.train())),
            "Invalid train manifest"
        );
    }
    ensure!(
        s.units
            .iter()
            .filter(|u| u.owner == team && u.train())
            .all(|u| s.train_for(team).is_some_and(|t| t.engine == Some(u.id))),
        "Missing train manifest"
    );
    ensure!(
        occupancy
            .iter()
            .zip(boarders)
            .all(|(counts, boarded)| boarded || counts.contains(&0)),
        "Opposing garrisons without a roof assault"
    );
    validate_airwing(&s, team)?;
    Ok((s, receipts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::Relay;

    #[test]
    fn guest_pings_round_trip_only_for_allies_and_require_a_valid_sender_and_marker() {
        let mut s = State::default();
        assert!(s.add_guest(1, s.decks[1].clone()));
        assert!(s.add_cpu(1, s.decks[1].clone(), 1));
        let request = Order::Ping {
            kind: isle_rules::PingKind::EnemySpotted,
            pos: [120., -320.],
        };
        let bytes = order(s.round, 7, request.clone()).unwrap();
        let received = read_order(&bytes[4..]).unwrap();
        assert_eq!(received, (s.round, 7, request));
        assert!(s.apply(2, received.2));
        assert!(s.for_seat(0).pings.is_empty());
        let ally = s.for_seat(1);
        assert_eq!(ally.pings[0].owner, 2);
        assert_eq!(read_snapshot(&snapshot(&ally).unwrap()[4..]).unwrap(), ally);

        for owner in [0, 3, usize::MAX] {
            rejects(&ally, |s| s.pings[0].owner = owner);
        }
        rejects(&ally, |s| s.pings.extend_from_within(..));
        rejects(&ally, |s| s.pings[0].sender = usize::MAX);
        rejects(&ally, |s| s.pings[0].age = isle_rules::PING_TICKS);
        rejects(&ally, |s| s.pings[0].pos = [f32::NAN, 0.]);
        rejects(&ally, |s| s.pings[0].pos = [0., s.map().size]);
        rejects(&ally, |s| s.phase = isle_rules::Phase::Finished);
    }

    #[test]
    fn contested_roof_and_pack_cooldown_round_trip_in_the_guest_view() {
        let mut s = State::default();
        assert!(s.apply(1, Order::Deck(catalog().starters[6].clone())));
        for seat in 0..2 {
            assert!(s.apply(
                seat,
                Order::Buy {
                    card: 0,
                    pos: s.map().entries[seat][0]
                }
            ));
            assert!(s.apply(seat, Order::Ready));
        }
        let roof = s.building(0).unwrap().pos;
        for u in &mut s.units {
            if u.mounted.take().is_some() {
                u.pos = roof;
                u.building = Some(0);
                u.close.engaged = true;
                if u.owner == 1 {
                    u.close.jump_ready = s.tick + 4 * HZ;
                }
            }
        }
        let view = s.for_seat(1);
        assert_eq!(view.units.iter().filter(|u| u.close.engaged).count(), 2);
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        let pack = view
            .units
            .iter()
            .position(|u| u.close.jump_ready > 0)
            .unwrap();
        rejects(&view, |s| s.units[pack].close.flight_ticks = 1);
        rejects(&view, |s| s.units[pack].close.jump_ready += 2 * HZ);
    }

    #[test]
    fn guest_sees_command_helicopter_landing_progress() {
        let mut s = State::default();
        let deck = catalog().starters[3].clone();
        let card = deck
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_command_lift")
            .unwrap();
        assert!(s.apply(1, Order::Deck(deck)));
        assert!(s.apply(
            1,
            Order::Buy {
                card,
                pos: s.map().entries[1][1]
            }
        ));
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        s.units[0].pos = s.map().zones[1].pos;
        for ticks in [HZ, isle_rules::LANDING_TICKS] {
            for _ in 0..HZ {
                s.step();
            }
            let view = s.for_seat(1);
            let decoded = read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap();
            assert_eq!(decoded.units[0].landing_ticks, ticks);
            rejects(&view, |s| {
                s.units[0].landing_ticks = isle_rules::LANDING_TICKS + 1
            });
        }
    }

    #[test]
    fn a_visible_tow_round_trips_without_disclosing_the_guns_orders() {
        let mut s = State::default();
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_field_gun_bombast")
            .unwrap();
        assert!(s.add_guest(0, s.decks[0].clone()));
        for (seat, card) in [(2, card), (1, 0)] {
            let pos = s.map().entries[s.team(seat)][1];
            assert!(s.apply(seat, Order::Buy { card, pos }));
        }
        for seat in s.human_seats() {
            assert!(s.apply(seat, Order::Ready));
        }
        assert!(s.units[1].hitched());
        let destination = [-1800., 0.];
        let aim = [-600., 0.];
        for action in [
            Action::Move(destination),
            Action::Unload,
            Action::AttackGround(aim),
        ] {
            let request = Order::Command {
                ids: vec![s.units[0].id],
                action,
                queue: true,
            };
            let frame = order(s.round, 1, request).unwrap();
            let (_, _, received) = read_order(&frame[4..]).unwrap();
            assert_eq!(s.apply_count(2, received), 1);
        }
        let own = read_snapshot(&snapshot(&s.for_seat(2)).unwrap()[4..]).unwrap();
        assert_eq!(
            own.units[0].orders,
            [
                Action::Move(destination),
                Action::Unload,
                Action::FireAfterUnload(aim)
            ]
        );
        assert!(s.for_seat(1).units.iter().all(|u| u.team == 1));
        s.units[0].pos = [-2200., 0.];
        s.units[2].pos = [-2100., 0.];
        s.step();
        let guest = s.for_seat(1);
        let visible = read_snapshot(&snapshot(&guest).unwrap()[4..]).unwrap();
        assert_eq!(visible, guest);
        assert!(visible.units[0].orders.is_empty());
        let gun = &visible.units[1];
        assert!(gun.hitched() && gun.orders.is_empty() && gun.ammo.is_empty());
        assert_ne!(gun.pos, visible.units[0].pos);
        rejects(&guest, |s| s.units[1].mounted = Some(s.units[2].id));
    }

    #[test]
    fn guest_pickup_round_trips_without_disclosing_orders_to_the_opponent() {
        let mut s = State::default();
        assert!(s.add_guest(0, s.decks[0].clone()));
        for seat in [2, 1] {
            let pos = s.map().entries[s.team(seat)][1];
            assert!(s.apply(seat, Order::Buy { card: 0, pos }));
        }
        for seat in s.human_seats() {
            assert!(s.apply(seat, Order::Ready));
        }
        let (carrier, squad) = (s.units[0].id, s.units[1].id);
        assert!(s.apply(2, Order::Disembark(vec![carrier])));
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = [-2000., 0.];
        // Both units are in plain sight of the opposing carrier.
        s.units[2].pos = [-2100., 0.];
        let board = Order::Command {
            ids: vec![squad],
            action: Action::Mount(carrier),
            queue: false,
        };
        let frame = order(s.round, 1, board).unwrap();
        let (_, _, request) = read_order(&frame[4..]).unwrap();
        assert_eq!(s.apply_count(2, request), 1);
        s.step();

        let round_trip = |seat| {
            let view = s.for_seat(seat);
            let bytes = snapshot(&view).unwrap();
            let decoded = read_snapshot(&bytes[4..]).unwrap();
            assert_eq!(decoded, view);
            decoded
        };
        let opponent = round_trip(1);
        for id in [carrier, squad] {
            let seen = opponent.units.iter().find(|u| u.id == id).unwrap();
            assert!(seen.orders.is_empty() && seen.path.is_empty());
        }
        let guest = round_trip(2);
        assert_eq!(guest.units[1].orders, [Action::Mount(carrier)]);
        assert_eq!(guest.units[0].orders, [Action::Pickup(squad)]);
        assert!(!guest.units[0].path.is_empty() && !guest.units[1].path.is_empty());
    }

    #[test]
    fn move_and_face_round_trips_as_one_guest_order() {
        let mut s = State::default();
        assert!(s.apply(1, Order::Starter));
        let id = s
            .units
            .iter()
            .find(|u| u.can_take_waypoint() && !u.can_fly())
            .unwrap()
            .id;
        let dest = s.map().entries[1][0];
        let request = Order::MoveFacing {
            id,
            movement: isle_rules::Travel::Fast,
            dest,
            heading: 1.25,
            queue: false,
        };
        let frame = order(s.round, 22, request.clone()).unwrap();
        let (_, _, received) = read_order(&frame[4..]).unwrap();
        assert_eq!(received, request);
        assert!(s.apply(1, received));
        let view = s.for_seat(1);
        let decoded = read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap();
        let unit = decoded.units.iter().find(|u| u.id == id).unwrap();
        assert_eq!(
            unit.orders.last(),
            Some(&Action::Face(isle_rules::Facing::Heading(1.25)))
        );
        rejects(&view, |s| {
            s.units.iter_mut().find(|u| u.id == id).unwrap().orders[0] =
                Action::Face(isle_rules::Facing::Heading(f32::NAN))
        });
    }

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
            queue: true,
            movement: isle_rules::Travel::Fast,
            slots: slots.clone(),
        };
        let frame = order(s.round, 32, request.clone()).unwrap();
        let (round, ticket, received) = read_order(&frame[4..]).unwrap();
        assert_eq!(ticket, 32);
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

    #[test]
    fn rail_manifest_round_trips_only_for_its_owner_and_requires_a_valid_train() {
        for map in 0..maps::COUNT {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            for seat in [0, 1] {
                assert!(s.apply(seat, Order::Ready));
            }
            let stop = &isle_rules::freight_line(map, 1).unwrap().stops[0];
            s.zones[stop.flag].owner = Some(1);
            let item = isle_rules::Reinforcement {
                card: 0,
                pos: stop.exit,
                gate: None,
                movement: isle_rules::Travel::Fast,
            };
            let request = Order::RailTo {
                station: 0,
                batch: vec![item],
            };
            let bytes = order(1, 9, request.clone()).unwrap();
            let (_, _, decoded) = read_order(&bytes[4..]).unwrap();
            assert_eq!(decoded, request);
            assert!(s.apply(1, decoded));
            let loading = s.for_seat(1);
            assert_eq!(
                read_snapshot(&snapshot(&loading).unwrap()[4..]).unwrap(),
                loading
            );
            rejects(&loading, |s| s.trains[0].cargo.clear());
            rejects(&loading, |s| {
                let item = s.trains[0].cargo[0].clone();
                s.trains[0].cargo.resize(6, item);
            });
            let send = order(1, 10, Order::SendTrain).unwrap();
            assert!(s.apply(1, read_order(&send[4..]).unwrap().2));
            for _ in 0..HZ {
                s.step();
            }
            let v = s.for_seat(1);
            assert_eq!(read_snapshot(&snapshot(&v).unwrap()[4..]).unwrap(), v);
            rejects(&v, |s| s.trains[0].cargo[0].card = usize::MAX);
            rejects(&v, |s| s.trains[0].metres = f32::NAN);
            rejects(&v, |s| s.trains[0].station = Some(42));
            rejects(&v, |s| s.trains[0].owner = 0);
            rejects(&v, |s| s.trains.clear());
            rejects(&v, |s| s.units[0].pos = [0., 0.]);
        }
    }

    fn rejects(input: &State, change: impl FnOnce(&mut State)) {
        let mut invalid = input.clone();
        change(&mut invalid);
        assert!(read_snapshot(&snapshot(&invalid).unwrap()[4..]).is_err());
    }

    #[test]
    fn guest_shelter_poses_belong_to_the_dismounted_squad() {
        use isle_rules::{CoverKind, SoldierPose};
        let mut game = State::default();
        assert!(game.apply(1, Order::Deck(catalog().starters[6].clone())));
        let pos = game.map().entries[1][1];
        assert!(game.apply(1, Order::Buy { card: 0, pos }));
        for seat in 0..2 {
            assert!(game.apply(seat, Order::Ready));
        }
        let mut s = game.for_seat(1);
        let i = s.units.iter().position(|u| u.mounted.is_some()).unwrap();
        let squad = &mut s.units[i];
        let carrier = squad.mounted.take().unwrap();
        squad.pos = [-8600., -200.];
        let pose = SoldierPose {
            pos: [-8598., -200.],
            cover: Some(CoverKind::Tree),
            low: true,
        };
        squad.shelter = vec![pose; squad.soldier_count()];
        squad.shelter[0].cover = None;
        squad.shelter[0].low = false;
        let j = s.units.iter().position(|u| u.id == carrier).unwrap();
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.units[i].shelter.push(pose));
        rejects(&s, |s| s.units[i].shelter[0].low = true);
        rejects(&s, |s| s.units[i].mounted = Some(carrier));
        rejects(&s, |s| s.units[i].building = Some(0));
        rejects(&s, |s| s.units[i].close.flight_ticks = 1);
        rejects(&s, |s| s.units[j].shelter.push(pose));
        for pos in [[f32::NAN, -200.], [-8576., -176.], [0., f32::INFINITY]] {
            rejects(&s, |s| s.units[i].shelter[0].pos = pos);
        }
        rejects(&s, |s| {
            let edge = s.map().size * 0.5;
            s.units[i].pos = [edge, 0.];
            for p in &mut s.units[i].shelter {
                p.pos = [edge + 1., 0.];
            }
        });
    }

    #[test]
    fn damaged_ground_wrecks_round_trip_without_a_live_unit_or_combat_report() {
        let mut game = State::default();
        let pos = game.map().entries[1][1];
        assert!(game.apply(1, Order::Buy { card: 0, pos }));
        for seat in 0..2 {
            assert!(game.apply(seat, Order::Ready));
        }
        let mut s = game.for_seat(1);
        let wreck = Wreck {
            id: s.next_id,
            kind: catalog()
                .units
                .iter()
                .position(|d| d.category == "TNK")
                .unwrap(),
            pos: [-8600., -200.],
            heading: 1.5,
            turret: -0.6,
            hp: Wreck::MAX_HP,
            tick: HZ,
            ..Default::default()
        };
        s.next_id += 1;
        s.tick = 180 * HZ;
        s.wrecks.push(wreck);
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        s.wrecks[0].hp -= 0.5;
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        for hp in [0., -1., Wreck::MAX_HP + 1., f32::NAN, f32::INFINITY] {
            rejects(&s, |s| s.wrecks[0].hp = hp);
        }
        rejects(&s, |s| s.wrecks[0].id = 0);
        rejects(&s, |s| s.wrecks[0].id = s.next_id);
        rejects(&s, |s| s.wrecks[0].id = s.units[0].id);
        rejects(&s, |s| s.wrecks.push(wreck));
        rejects(&s, |s| s.wrecks[0].kind = usize::MAX);
        rejects(&s, |s| {
            s.wrecks[0].kind = catalog().units.iter().position(|d| d.can_fly()).unwrap()
        });
        rejects(&s, |s| s.wrecks[0].pos[1] = f32::NAN);
        rejects(&s, |s| s.wrecks[0].heading = f32::INFINITY);
        rejects(&s, |s| s.wrecks[0].turret = f32::NAN);
        rejects(&s, |s| s.wrecks[0].tick = s.tick + 1);
        s.wrecks.clear();
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
    }

    #[test]
    fn terrain_destruction_round_trips_and_rejects_invalid_holes() {
        let mut s = State::default().for_seat(1);
        let hole = maps::Crater {
            pos: [-8600., -200.],
            radius: 8.,
        };
        s.terrain = vec![hole].into();
        let got = read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap();
        assert_eq!(got.terrain, s.terrain);
        assert!(got.map().infantry_cover(hole.pos));
        for radius in [-1., 0., f32::NAN, maps::Crater::MAX_RADIUS + 1.] {
            rejects(&s, |view| {
                view.terrain = vec![maps::Crater { radius, ..hole }].into()
            });
        }
        rejects(&s, |view| {
            view.terrain = vec![maps::Crater {
                pos: [f32::NAN, 0.],
                ..hole
            }]
            .into()
        });
    }

    #[test]
    fn resupply_target_survives_guest_orders_and_snapshots() {
        let mut s = State::default();
        let pos = s.map().entries[1][1];
        let card = s.decks[1]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].mobile_supply())
            .unwrap();
        assert!(s.apply(1, Order::Buy { card, pos }));
        let tank = s.decks[1]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].category == "TNK" && c.transport.is_none())
            .unwrap();
        assert!(s.apply(1, Order::Buy { card: tank, pos }));
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        let target = s.units[1].id;
        let action = Action::Resupply(target);
        let request = Order::Command {
            ids: vec![s.units[0].id],
            action,
            queue: true,
        };
        let bytes = order(1, 5, request.clone()).unwrap();
        let (_, _, decoded) = read_order(&bytes[4..]).unwrap();
        assert_eq!(request, decoded);
        assert!(s.apply(1, decoded));
        let view = s.for_seat(1);
        assert_eq!(view.units[0].orders, [action]);
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| {
            s.units[0].orders[0] = Action::Resupply(s.next_id)
        });
    }

    #[test]
    fn auto_smoke_is_an_immediate_guest_setting_for_launchers_only() {
        let mut s = State::default();
        let pos = s.map().entries[1][1];
        for name in ["support_truck", "support_fob"] {
            let card = s.decks[1]
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == name)
                .unwrap();
            assert!(s.apply(1, Order::Buy { card, pos }));
        }
        let toggle = Order::Command {
            ids: s.units.iter().map(|u| u.id).collect(),
            action: Action::AutoSmoke(false),
            queue: false,
        };
        let bytes = order(1, 4, toggle).unwrap();
        assert!(s.apply(1, read_order(&bytes[4..]).unwrap().2));
        let view = s.for_seat(1);
        assert!(view.units[0].auto_smoke_disabled);
        assert!(!view.units[1].auto_smoke_disabled);
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| s.units[1].auto_smoke_disabled = true);
        rejects(&view, |s| s.units[0].auto_evade_disabled = true);
        rejects(&view, |s| s.units[0].orders.push(Action::AutoSmoke(false)));
    }

    #[test]
    fn refill_trip_preserves_the_hosts_return_point_in_guest_snapshots() {
        let mut s = State::default();
        let pos = s.map().entries[1][1];
        for name in ["support_truck", "support_fob"] {
            let card = s.decks[1]
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == name)
                .unwrap();
            assert!(s.apply(1, Order::Buy { card, pos }));
        }
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        s.units[0].supply_points = 0;
        let truck = s.units[0].id;
        let fob = s.units[1].id;
        let home = s.units[0].pos;
        let toggle = Order::Command {
            ids: vec![truck],
            action: Action::AutoRefill(true),
            queue: false,
        };
        let bytes = order(1, 4, toggle).unwrap();
        assert!(s.apply(1, read_order(&bytes[4..]).unwrap().2));
        let request = Order::Command {
            ids: vec![truck],
            action: Action::Refill,
            queue: false,
        };
        let bytes = order(1, 5, request).unwrap();
        assert!(s.apply(1, read_order(&bytes[4..]).unwrap().2));
        let view = s.for_seat(1);
        assert_eq!(view.units[0].orders, [Action::Refilling { fob, home }]);
        assert!(view.units[0].auto_refill);
        rejects(&view, |s| s.units[1].auto_refill = true);
        rejects(&view, |s| s.units[0].orders.push(Action::AutoRefill(true)));
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| {
            s.units[0].orders[0] = Action::Refilling {
                fob,
                home: [f32::NAN, 0.],
            }
        });
        rejects(&view, |s| {
            s.units[0].orders[0] = Action::Refilling {
                fob: s.next_id,
                home,
            }
        });
    }

    #[test]
    fn supply_stock_round_trips_and_is_bounded_by_capacity() {
        let mut s = State::default();
        let card = s.decks[1]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "support_truck")
            .unwrap();
        let pos = s.map().entries[1][1];
        assert!(s.apply(1, Order::Buy { card, pos }));
        s.units[0].supply_points = 513;
        s.units[0].refill_ticks = HZ;
        let view = s.for_seat(1);
        assert_eq!(view.units[0].supply_points, 513);
        assert_eq!(view.units[0].refill_ticks, HZ);
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| s.units[0].supply_points = 751);
        rejects(&view, |s| {
            s.units[0].refill_ticks = isle_rules::SUPPLY_SERVICE_TICKS
        });
    }

    #[test]
    fn smoke_screens_and_flying_canisters_round_trip() {
        let mut s = State::default().for_seat(1);
        s.smoke.push(isle_rules::SmokeScreen {
            team: 1,
            pos: [0.; 2],
            radius: isle_rules::SmokeCanister::radius(true),
            start: 0,
            end: isle_rules::CANISTER_SMOKE_TICKS,
        });
        s.canisters.push(isle_rules::SmokeCanister {
            team: 1,
            origin: [0.; 2],
            pos: [5.; 2],
            launched: 0,
            landing: isle_rules::SmokeCanister::flight_ticks(true),
            grenade: true,
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.smoke[0].radius = f32::NAN);
        rejects(&s, |s| s.smoke[0].end += 1);
        for effect in catalog()
            .units
            .iter()
            .flat_map(|u| &u.weapons)
            .filter_map(|w| w.smoke)
        {
            s.smoke[0].radius = effect.radius;
            s.smoke[0].end = effect.duration_ticks();
            assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        }
        rejects(&s, |s| s.canisters[0].landing = 0);
        rejects(&s, |s| s.canisters[0].pos = [f32::INFINITY; 2]);
    }

    #[test]
    fn counter_battery_and_crew_clocks_round_trip_only_on_artillery() {
        use isle_rules::Emplacement;
        let mut game = State::default();
        let deck = catalog()
            .starters
            .iter()
            .find(|d| {
                d.cards
                    .iter()
                    .any(|c| catalog().units[c.unit].id == "vanguard_thunderhead")
            })
            .unwrap();
        let card = deck
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "vanguard_thunderhead")
            .unwrap();
        assert!(game.apply(1, Order::Deck(deck.clone())));
        let pos = game.map().entries[1][1];
        assert!(game.apply(1, Order::Buy { card, pos }));
        for team in [0, 1] {
            assert!(game.apply(team, Order::Ready));
        }
        let id = game.units[0].id;
        assert!(game.apply(
            1,
            Order::Command {
                ids: vec![id],
                action: Action::CounterBattery(true),
                queue: false
            }
        ));
        game.units[0].veterancy = 0;
        let pack = game.units[0].pack_ticks();
        game.units[0].battery.position = Emplacement::Packing(pack);
        game.units[0].veterancy = 1;
        let s = game.for_seat(1);
        assert!(s.units[0].battery.counter_battery);
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| {
            s.units[0].battery.position = Emplacement::Packing(pack + 1)
        });
        rejects(&s, |s| {
            s.units[0].battery.position = Emplacement::SettingUp(0)
        });
        rejects(&s, |s| s.units[0].battery.automatic = true);
        rejects(&s, |s| s.units[0].battery.rounds = u32::MAX);
    }

    #[test]
    fn guest_rejects_invalid_weapon_timers() {
        let mut game = State::default();
        assert!(game.apply(1, Order::Starter));
        let s = game.for_seat(1);
        let i = s.units.iter().position(|u| !u.timers.is_empty()).unwrap();
        rejects(&s, |s| s.units[i].timers[0] = f32::NAN);
        rejects(&s, |s| s.units[i].timers[0] = -1.);
        rejects(&s, |s| s.units[i].timers.push(0.));
    }

    #[test]
    fn split_fire_and_mid_burst_progress_are_private_to_the_owning_guest() {
        use isle_rules::{WeaponPhase, WeaponState};
        let mut game = State::default();
        assert!(game.add_guest(0, game.decks[0].clone()));
        for (seat, unit) in [(2, "sdf_bastion_mbt"), (1, "vanguard_command_squad")] {
            let team = game.team(seat);
            let card = game.decks[team]
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == unit)
                .unwrap();
            let pos = game.map().entries[team][1];
            assert!(game.apply(seat, Order::Buy { card, pos }));
        }
        for seat in game.human_seats() {
            assert!(game.apply(seat, Order::Ready));
        }
        let (carrier, squad) = (game.units[1].id, game.units[2].id);
        assert!(game.apply(1, Order::Disembark(vec![carrier])));
        for (i, unit) in game.units.iter_mut().enumerate() {
            unit.pos = [-2200. + 25. * i as f32, 0.];
            unit.return_fire = i != 0;
        }
        assert!(game.apply(
            2,
            Order::Command {
                ids: vec![game.units[0].id],
                action: Action::Attack(carrier),
                queue: false,
            },
        ));
        for _ in 0..HZ / 2 {
            game.step();
        }
        let owner = game.for_seat(2);
        let decoded = read_snapshot(&snapshot(&owner).unwrap()[4..]).unwrap();
        let tank = &decoded.units[0];
        assert_eq!(tank.weapons[0].target, Some(carrier));
        assert_eq!(tank.weapons[1].target, Some(squad));
        assert_eq!(tank.weapons[0].bearing, game.units[0].weapons[0].bearing);
        assert!(tank.weapons[0].bearing.is_some());
        assert_eq!(tank.weapon_phase(0), WeaponPhase::Aiming(0.25));
        assert_eq!(
            tank.weapon_phase(1),
            WeaponPhase::Firing { left: 9, total: 10 }
        );
        assert_eq!(tank.timers, game.units[0].timers);
        for seat in 0..2 {
            let other = game.for_seat(seat);
            assert_eq!(other.units[0].id, game.units[0].id);
            assert!(other.units[0].weapons.is_empty());
        }
        rejects(&owner, |s| s.units[0].weapons.push(WeaponState::default()));
        rejects(&owner, |s| s.units[0].weapons[0].bearing = Some(f32::NAN));
        rejects(&owner, |s| s.units[0].weapons[1].left = 11);
        rejects(&owner, |s| s.units[0].weapons[0].total = 10);
        rejects(&owner, |s| s.units[0].weapons[0].target = Some(s.next_id));
        rejects(&owner, |s| {
            s.units[0].weapons[1].target = Some(s.units[0].id)
        });
        rejects(&owner, |s| s.units[1].weapons = s.units[0].weapons.clone());
    }

    #[test]
    fn observed_aircraft_falls_and_ground_blasts_round_trip_with_bounded_motion() {
        use isle_rules::{AircraftFall, CombatEvent, Impact, Outcome};
        let mut s = incoming();
        let fall = AircraftFall::new(s.next_id, HZ, [10., 30.], [-75., 40.], 42.);
        s.next_id += 1;
        s.tick = fall.landing;
        s.falls.push(fall);
        s.combat.push(CombatEvent {
            id: 1,
            tick: fall.landing,
            source: None,
            impact: Some(Impact {
                pos: fall.touchdown(),
                unit: None,
                outcome: Outcome::Crash {
                    radius: AircraftFall::RADIUS,
                },
            }),
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.falls[0].id = 0);
        rejects(&s, |s| s.falls[0].velocity[0] = f32::NAN);
        rejects(&s, |s| s.falls[0].velocity[1] = 20_000.);
        rejects(&s, |s| s.falls[0].height = f32::INFINITY);
        rejects(&s, |s| s.falls[0].landing += 1);
        rejects(&s, |s| s.falls.push(fall));
        rejects(&s, |s| {
            s.combat[0].impact.as_mut().unwrap().outcome = Outcome::Crash { radius: 2000 }
        });
        s.combat.clear();
        rejects(&s, |s| s.tick += isle_rules::COMBAT_WINDOW);
        rejects(&s, |s| s.tick = fall.start - 1);
    }

    #[test]
    fn combat_reports_are_bounded_ordered_and_checked_before_playback() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, MAX_COMBAT_EVENTS, Outcome};
        let mut s = incoming();
        s.tick = HZ;
        let unit = CombatUnit::from(
            s.units
                .iter()
                .find(|u| !catalog().units[u.kind].weapons.is_empty())
                .unwrap(),
        );
        let opponent = CombatUnit {
            id: s.next_id,
            owner: 0,
            ..unit
        };
        s.next_id += 1;
        let sample = CombatEvent {
            id: 1,
            tick: s.tick,
            source: Some(Launch::new(unit, 0)),
            impact: Some(Impact {
                pos: opponent.pos,
                unit: Some(opponent),
                outcome: Outcome::Glance,
            }),
        };
        let mut flying = sample;
        flying.impact = None;
        flying.source.as_mut().unwrap().stage = isle_rules::ShotStage::Flying {
            aim: [30., 8.],
            target: Some(opponent),
            landing: s.tick + 12,
        };
        s.combat.push(flying);
        s.guidance.push((flying.id, [25., 7.]));
        s.flares.push(isle_rules::FlareBurst {
            tick: s.tick,
            origin: [20., 0.],
            heading: 0.,
            kind: catalog().units.iter().position(|d| d.can_fly()).unwrap(),
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.flares[0].heading = f32::NAN);
        rejects(&s, |s| s.flares[0].kind = usize::MAX);
        rejects(&s, |s| s.flares[0].tick += 1);
        s.flares.clear();
        rejects(&s, |s| s.guidance[0].1[0] = f32::INFINITY);
        rejects(&s, |s| s.guidance.push(s.guidance[0]));
        rejects(&s, |s| s.guidance[0].0 = 0);
        s.guidance.clear();
        rejects(&s, |s| s.combat[0].impact = sample.impact);
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().stage = isle_rules::ShotStage::Landed
        });
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().stage = isle_rules::ShotStage::Flying {
                aim: opponent.pos,
                target: Some(CombatUnit {
                    kind: usize::MAX,
                    ..opponent
                }),
                landing: s.tick + 12,
            }
        });
        s.combat.clear();
        let shell = isle_rules::ShellTrace {
            kind: isle_rules::ShellKind::Plasma,
            position: [0., 180., 0.],
            direction: [1., 0., 0.],
        };
        s.shells.push(shell);
        let blast_radius = catalog()
            .units
            .iter()
            .flat_map(|unit| &unit.weapons)
            .find(|w| isle_rules::ShellKind::from_weapon(&w.id) == Some(shell.kind))
            .unwrap()
            .artillery
            .unwrap()
            .blast_radius;
        let mut landing = sample;
        landing.source = None;
        let hit = landing.impact.as_mut().unwrap();
        hit.outcome = Outcome::Detonation {
            kind: shell.kind,
            radius: blast_radius,
        };
        hit.unit = None;
        s.combat.push(landing);
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| {
            s.combat[0].impact.as_mut().unwrap().outcome = Outcome::Detonation {
                kind: shell.kind,
                radius: u16::MAX,
            }
        });
        rejects(&s, |s| s.combat[0].source = sample.source);
        rejects(&s, |s| {
            s.combat[0].impact.as_mut().unwrap().unit = Some(opponent)
        });
        s.combat.clear();
        rejects(&s, |s| s.shells[0].position[1] = f32::NAN);
        rejects(&s, |s| s.shells[0].direction[0] = f32::MAX);
        rejects(&s, |s| s.shells.resize(MAX_COMBAT_EVENTS + 1, shell));
        let baseline_bytes = snapshot(&s).unwrap().len();
        for id in 1..=MAX_COMBAT_EVENTS as u32 {
            s.combat.push(CombatEvent { id, ..sample });
        }
        let bytes = snapshot(&s).unwrap();
        assert!(bytes.len() - baseline_bytes < 8192);
        assert_eq!(read_snapshot(&bytes[4..]).unwrap(), s);
        rejects(&s, |s| {
            s.combat.push(CombatEvent {
                id: MAX_COMBAT_EVENTS as u32 + 1,
                ..sample
            })
        });
        rejects(&s, |s| s.combat[0].tick += 1);
        rejects(&s, |s| s.combat[0].tick = 1);
        rejects(&s, |s| s.combat[1].id = 1);
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().slot = usize::MAX
        });
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().unit.kind = usize::MAX
        });
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().unit.owner = usize::MAX
        });
        rejects(&s, |s| {
            s.combat[0].source.as_mut().unwrap().unit.pos[0] = f32::NAN
        });
        rejects(&s, |s| {
            s.combat[0].impact.as_mut().unwrap().pos[1] = f32::MAX
        });
        rejects(&s, |s| {
            s.combat[0].impact = None;
            s.combat[0].source = None;
        });
    }

    #[test]
    fn only_the_owning_guest_sees_and_can_relaunch_a_serviced_plane() {
        let mut s = State::default();
        let deck = s.decks[0].clone();
        let card = deck
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].category == "AIR")
            .unwrap();
        assert!(s.add_guest(0, deck));
        for seat in s.human_seats() {
            assert!(s.apply(seat, Order::Ready));
        }
        let request = order(1, 1, Order::BuyPlane(card)).unwrap();
        let (_, _, purchase) = read_order(&request[4..]).unwrap();
        assert!(s.apply(2, purchase));
        let check = |s: &State| {
            let view = s.for_seat(2);
            assert_eq!(view.air_slots(0).count(), 1);
            assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
            assert_eq!(s.for_seat(0).air_slots(0).count(), 0);
            assert!(s.for_seat(1).hangar.is_empty());
            view
        };
        let ready = check(&s);
        assert!(ready.deliveries.is_empty());
        assert!(!ready.hangar[0].crew.auto_evade_disabled);
        let toggle = Order::Command {
            ids: vec![ready.hangar[0].id],
            action: Action::AutoEvade(false),
            queue: false,
        };
        let bytes = order(1, 2, toggle).unwrap();
        let toggle = read_order(&bytes[4..]).unwrap().2;
        assert!(!s.apply(0, toggle.clone()));
        assert!(s.apply(2, toggle));
        assert!(check(&s).hangar[0].crew.auto_evade_disabled);
        let pos = s.map().entries[0][0];
        let launch = Order::LaunchPlanes {
            ids: vec![ready.hangar[0].id],
            pos,
            gate: None,
            movement: isle_rules::Travel::Normal,
        };
        let request = order(1, 2, launch.clone()).unwrap();
        assert_eq!(read_order(&request[4..]).unwrap(), (1, 2, launch.clone()));
        assert!(!s.apply(0, launch.clone()));
        assert!(s.apply(2, launch));
        let incoming = check(&s);
        assert!(incoming.deliveries[0].crew.unwrap().auto_evade_disabled);
        rejects(&incoming, |v| v.deliveries[0].crew = None);
        for _ in 0..isle_rules::DELIVERY_DELAY_TICKS {
            s.step();
        }
        s.units[0].points_destroyed = 385;
        s.units[0].promotion_points = 19;
        assert_eq!(check(&s).units[0].promotion_points, 19);
        assert_eq!(check(&s).units[0].points_destroyed, 385);
        assert!(check(&s).units[0].auto_evade_disabled);
        assert!(s.for_seat(0).units.iter().all(|u| !u.auto_evade_disabled));
        let id = s.units[0].id;
        let burst = Order::Command {
            ids: vec![id],
            action: Action::Flares,
            queue: false,
        };
        let bytes = order(1, 3, burst).unwrap();
        let burst = read_order(&bytes[4..]).unwrap().2;
        assert!(!s.apply(0, burst.clone()));
        assert!(s.apply(2, burst));
        assert!(check(&s).units[0].flares_spent);
        rejects(&check(&s), |v| v.units[0].orders.push(Action::Flares));
        s.units[0].pos[0] = -s.map().size * 0.5 + 1.;
        s.units[0].heading = std::f32::consts::PI;
        assert!(s.apply(
            2,
            Order::Command {
                ids: vec![id],
                action: Action::Evacuate,
                queue: false
            }
        ));
        s.step();
        let view = check(&s);
        assert_eq!(view.hangar[0].crew.points_destroyed, 385);
        assert_eq!(view.hangar[0].crew.promotion_points, 19);
        assert!(view.hangar[0].crew.auto_evade_disabled);
        rejects(&view, |v| v.hangar[0].owner = 2);
        rejects(&view, |v| v.hangar[0].crew.slot = AIRWING_LIMIT);
        rejects(&view, |v| v.hangar[0].card = usize::MAX);
        rejects(&view, |v| v.hangar[0].ready = u32::MAX);
        rejects(&view, |v| v.hangar[0].service_until[0] = u32::MAX);
        rejects(&view, |v| v.hangar.push(v.hangar[0].clone()));
        assert_eq!(
            view.hangar[0].ready,
            s.tick + isle_rules::SUPPLY_SERVICE_TICKS
        );
        for _ in s.tick..view.hangar[0].ready {
            s.step();
        }
        let launch = Order::Relaunch {
            id,
            pos,
            gate: None,
            movement: isle_rules::Travel::Normal,
        };
        assert!(!s.apply(0, launch.clone()));
        assert!(s.apply(2, launch));
        check(&s);
        assert!(s.apply(0, Order::Forfeit));
        for seat in s.human_seats() {
            assert!(s.apply(seat, Order::Rematch));
        }
        assert_eq!(s.air_slots(2).count(), 0);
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
    fn link_statistics_reject_invalid_loss_in_either_direction() {
        for (down, up, valid) in [
            (0, None, true),
            (1000, Some(1000), true),
            (1001, None, false),
            (1, Some(1001), false),
        ] {
            let receipts = Receipts {
                peers: vec![(1, 32, down, up)],
                ..Receipts::default()
            };
            let bytes = view(incoming(), &receipts).unwrap();
            assert_eq!(read_view(&bytes[4..]).is_ok(), valid);
        }
    }

    #[test]
    fn validates_commander_metadata_before_accessing_cards() {
        let s = incoming();
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.cpu[0].team = 2);
        rejects(&s, |s| s.cpu[0].difficulty = isle_rules::DIFFICULTIES.len());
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
                assert!(s.apply(
                    seat,
                    Order::Buy {
                        card: 0,
                        pos: s.map().entries[s.team(seat)][0]
                    }
                ));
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
    fn snapshot_credit_limit_excludes_the_end_of_regulation() {
        let mut s = State::default().for_seat(1);
        s.tick = s.duration();
        s.phase = isle_rules::Phase::Finished;
        s.credits[1] = isle_rules::START_CREDITS
            + (s.regulation() - 1) / isle_rules::INCOME_TICKS * isle_rules::INCOME;
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.credits[1] += 1);
    }

    #[test]
    fn delivery_horizon_tracks_gate_delay_and_allied_stock() {
        let mut s = incoming();
        let stock = validate_rosters(&s, s.team(1)).unwrap();
        s.deliveries[0].tick = s.tick + isle_rules::DELIVERY_DELAY_TICKS * stock;
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.deliveries[0].tick += 1);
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
        rejects(&s, |s| s.units[0].orders.push(Action::Pickup(0)));
        rejects(&s, |s| s.units[0].orders.push(Action::Pickup(s.next_id)));
        rejects(&s, |s| s.units[0].pos = [s.map().size, 0.]);
        rejects(&s, |s| s.units[0].landing_ticks = 1);
        rejects(&s, |s| s.units[0].ammo = vec![u32::MAX; 2]);
        rejects(&s, |s| s.zones[0].progress = 1.5);
        rejects(&s, |s| s.buildings[0] = f32::NAN);
    }

    #[test]
    fn building_damage_round_trips_multiple_sides_and_rejects_invalid_points() {
        let mut host = State::default();
        let id = host.map().buildings.len() + 1;
        let sides = [11., 0., 18.25, 0.];
        host.buildings[id] -= 29.25;
        host.building_damage.insert(id, sides);
        let guest = host.for_seat(1);
        let data = snapshot(&guest).unwrap();
        assert!(data.len() < 4096);
        let received = read_snapshot(&data[4..]).unwrap();
        assert_eq!(received.building_damage[&id], sides);
        assert_eq!(received, guest);

        rejects(&guest, |s| {
            s.building_damage.insert(s.map().site_count(), sides);
        });
        rejects(&guest, |s| {
            s.building_damage.insert(0, [0.01; 4]);
        });
        rejects(&guest, |s| {
            s.building_damage.insert(id, [0.; 4]);
        });
        // The original two sides already account for every point of HP lost.
        for invalid in [-1., 1., f32::NAN, f32::INFINITY] {
            rejects(&guest, |s| {
                s.building_damage.get_mut(&id).unwrap()[1] = invalid;
            });
        }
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
        for _ in 0..DIG_IN_TICKS {
            s.step();
        }
        let mut view = s.for_seat(1);
        let id = view.units[1].building.unwrap();
        view.units[0].orders.push(Action::AttackBuilding(id));
        assert_eq!(read_snapshot(&snapshot(&view).unwrap()[4..]).unwrap(), view);
        rejects(&view, |s| s.tick = DIG_IN_TICKS - 1);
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
        s.tick = 480 * HZ;
        s.relay = Some(Relay {
            pos: [-2000., 0.],
            opens: 600 * HZ,
            until: 900 * HZ,
            ..Default::default()
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.relay.as_mut().unwrap().pos[1] = f32::NAN);
        rejects(&s, |s| s.relay.as_mut().unwrap().side = Some(2));
        rejects(&s, |s| s.relay.as_mut().unwrap().held = 16 * HZ);
        rejects(&s, |s| s.relay.as_mut().unwrap().beneficiary = Some(2));
        rejects(&s, |s| s.zone_shift = 1);
        rejects(&s, |s| s.relay.as_mut().unwrap().until = 0);
        // A last-tick win keeps moving after the five-minute window closes.
        s.tick = 915 * HZ;
        s.zone_shift = 1;
        let r = s.relay.as_mut().unwrap();
        r.resolved = true;
        r.side = Some(1);
        r.held = isle_rules::RELAY_HOLD_TICKS;
        r.until = 900 * HZ + r.result_ticks();
        let view = read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap();
        assert_eq!(view.zone_offset_metres(), 250);
        rejects(&s, |s| s.relay.as_mut().unwrap().until += 1);
        s.relay = None;
        s.tick = 660 * HZ;
        s.zone_shift = 1;
        let view = read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap();
        assert_eq!(view.map().zones[5].pos[0], 500.);
        rejects(&s, |s| s.zone_shift = 2);
        s.tick = 1080 * HZ;
        s.relay = Some(Relay {
            pos: [-2000., 0.],
            beneficiary: Some(0),
            opens: 1200 * HZ,
            until: 1500 * HZ,
            ..Default::default()
        });
        assert_eq!(read_snapshot(&snapshot(&s).unwrap()[4..]).unwrap(), s);
        rejects(&s, |s| s.relay.as_mut().unwrap().opens += HZ);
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
            let body = order(9, 1, req.clone()).unwrap();
            assert_eq!(read_order(&body[4..]).unwrap(), (9, 1, req));
        }
    }
}

#[test]
fn intact_town_blocks_do_not_repeat_in_each_network_snapshot() {
    for map in 0..maps::COUNT {
        let mut s = State::default();
        assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
        let mut guest = s.for_seat(1);
        let id = guest.map().buildings.len() + 1;
        guest.buildings[id] = 0.;
        let data = snapshot(&guest).unwrap();
        assert!(data.len() < 4096, "{} bytes on map {map}", data.len());
        assert_eq!(
            read_snapshot(&data[4..]).unwrap().buildings,
            guest.buildings
        );
    }
}
