use super::*;

#[test]
fn opening_uses_deck_groups_and_paired_stock_before_the_clock_runs() {
    let mut game = State::default();
    assert!(game.apply(0, Order::Starter));
    assert!(game.credits[0] >= 100 && game.credits[0] < START_CREDITS);
    assert!(game.units.iter().any(|u| u.mounted.is_some()));
    for (i, card) in game.decks[0].cards.iter().enumerate() {
        let bought = game
            .units
            .iter()
            .filter(|u| u.card == i && u.mounted.is_none())
            .count();
        assert_eq!(card.quantity - game.remaining[0][i], bought as u32);
    }
    assert_eq!(game.tick, 0);
    assert!(game.for_seat(1).units.is_empty());
    assert!(game.apply(0, Order::Ready));
    let frozen = game.clone();
    assert!(!game.apply(0, Order::Starter));
    assert!(!game.apply(0, Order::ResetPlan));
    game.step();
    assert_eq!(game, frozen);
}

fn playing() -> State {
    let mut s = State::default();
    for team in [0, 1] {
        assert!(s.apply(team, Order::Ready));
    }
    s
}

fn advance(state: &mut State, ticks: u32) {
    for _ in 0..ticks {
        state.step();
    }
}

#[test]
fn capture_is_rectangular_timed_and_contested_before_payout() {
    let mut s = playing();
    let zone = &s.map().zones[0];
    let at = |f: f32| [zone.pos[0] + f * zone.size[0], zone.pos[1]];
    let unit = Unit {
        id: 1,
        kind: s.decks[0].cards[3].unit,
        hp: 100.,
        morale: 100.,
        return_fire: true,
        pos: at(-0.5),
        ..Default::default()
    };
    s.units.push(unit.clone());
    advance(&mut s, 3 * HZ - 1);
    assert_eq!(s.zones[0].owner, None);
    s.step();
    assert_eq!(s.zones[0].owner, Some(0));
    s.units.push(Unit {
        team: 1,
        id: 2,
        pos: at(0.5),
        ..unit
    });
    advance(&mut s, HZ);
    assert!(s.zones[0].contested);
    assert_eq!(s.scores, [0, 0]);
    s.units.clear();
    advance(&mut s, SCORE_TICKS);
    assert_eq!(s.scores, [zone.points, 0]);
}

#[test]
fn income_stops_at_the_bell_and_contest_extends_once() {
    let mut s = playing();
    s.tick = INCOME_TICKS - 1;
    s.step();
    assert_eq!(s.credits, [START_CREDITS + INCOME; 2]);
    s.tick = s.regulation() - 1;
    let pos = s.map().zones[0].pos;
    for team in 0..2 {
        s.units.push(Unit {
            id: team as u32 + 1,
            team,
            kind: s.decks[0].cards[3].unit,
            pos,
            hp: 20.,
            return_fire: true,
            ..Default::default()
        });
    }
    s.step();
    assert!(s.overtime);
    assert_eq!(s.phase, Phase::Playing);
    assert_eq!(s.credits, [START_CREDITS + INCOME; 2]);
    advance(&mut s, 30 * HZ);
    assert_eq!(s.phase, Phase::Finished);
    assert_eq!(s.winner, None);
    assert_eq!(s.tick, s.regulation() + 30 * HZ);
}

#[test]
fn per_gate_dispatch_is_atomic_and_exactly_three_seconds_apart() {
    let mut s = playing();
    let pos = s.map().zones[0].pos;
    let before = s.clone();
    assert!(!s.apply(0, Order::Wave(vec![(0, pos), (usize::MAX, pos)])));
    assert_eq!(s, before);
    assert!(s.apply(0, Order::Wave(vec![(0, pos), (1, pos)])));
    assert_eq!(s.deliveries[1].tick, 6 * HZ);
    advance(&mut s, 3 * HZ - 1);
    assert!(s.units.is_empty());
    s.step();
    assert_eq!(s.units.len(), 2);
    assert_eq!(s.units[1].mounted, Some(s.units[0].id));
    assert!(!s.units[0].path.is_empty());
    advance(&mut s, 3 * HZ);
    assert_eq!(s.units.len(), 4);
    assert_eq!(s.units[0].pos, s.units[1].pos);
}

fn order(s: &mut State, id: u32, action: Action) -> bool {
    s.apply(
        0,
        Order::Command {
            ids: vec![id],
            action,
            queue: false,
        },
    )
}

fn squad() -> State {
    let mut s = State::default();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card: 0, pos }));
    assert!(s.apply(0, Order::Ready));
    assert!(s.apply(1, Order::Ready));
    s
}

#[test]
fn passenger_can_reboard_and_motion_tracks_carrier() {
    let mut s = squad();
    let [carrier, passenger] = [s.units[0].id, s.units[1].id];
    assert!(!order(&mut s, passenger, Action::Move([0., 0.])));
    assert!(order(&mut s, carrier, Action::Unload));
    assert_eq!(s.units[1].mounted, None);
    assert!(order(&mut s, passenger, Action::Mount(carrier)));
    advance(&mut s, HZ);
    assert_eq!(s.units[1].mounted, Some(carrier));
    let destination = s.map().zones[0].pos;
    assert!(order(&mut s, carrier, Action::Fast(destination)));
    assert!(s.apply(
        0,
        Order::Command {
            ids: vec![carrier],
            action: Action::Reverse(s.map().entries[0][1]),
            queue: true
        }
    ));
    assert_eq!(s.units[0].orders.len(), 2);
    advance(&mut s, HZ);
    assert_eq!(s.units[0].pos, s.units[1].pos);
    assert!(order(&mut s, carrier, Action::Stop));
    assert!(s.units[0].path.is_empty() && s.units[0].orders.is_empty());
}

#[test]
fn normal_foot_squad_can_occupy_leave_and_dig_in() {
    let mut s = squad();
    let [carrier, passenger] = [s.units[0].id, s.units[1].id];
    assert!(order(&mut s, carrier, Action::Unload));
    s.units[1].pos = s.map().buildings[0].pos;
    assert!(!order(&mut s, carrier, Action::Garrison(0)));
    assert!(order(&mut s, passenger, Action::Garrison(0)));
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].building, Some(0));
    assert!(order(&mut s, passenger, Action::Ungarrison));
    advance(&mut s, 2 * HZ);
    assert_eq!(s.units[1].building, None);
    assert!(order(&mut s, passenger, Action::DigIn));
    let id = s.map().buildings.len();
    advance(&mut s, 30 * HZ - 1);
    assert_eq!(s.buildings.len(), id);
    s.step();
    assert_eq!(s.buildings.len(), id + 1);
    assert_eq!(s.units[1].building, Some(id));
    assert!(s.units[1].dug_in);
}

#[test]
fn mixed_team_command_and_nonfinite_target_cannot_change_state() {
    let mut s = squad();
    let id = s.units[0].id;
    let before = s.clone();
    assert!(!s.apply(
        1,
        Order::Command {
            ids: vec![id],
            action: Action::Stop,
            queue: false
        }
    ));
    assert!(!order(&mut s, id, Action::Move([f32::NAN, 0.])));
    assert!(!order(&mut s, id, Action::Attack(id)));
    assert_eq!(s, before);
}

#[test]
fn resupply_waits_four_seconds_before_repairs() {
    let mut s = squad();
    let hp = s.units[0].hp;
    s.units[0].hp = hp * 0.5;
    advance(&mut s, 4 * HZ - 1);
    assert_eq!(s.units[0].hp, hp * 0.5);
    s.step();
    assert!((s.units[0].hp - hp * 0.6).abs() < 0.001);
}

fn skirmish() -> State {
    let mut s = State::default();
    for seat in [0, 1] {
        let point = s.map().entries[seat][1];
        assert!(s.apply(
            seat,
            Order::Buy {
                card: if seat == 0 { 8 } else { 0 },
                pos: point
            }
        ));
        assert!(s.apply(seat, Order::Ready));
    }
    s
}

#[test]
fn spotted_target_orders_expire_outside_vision_and_never_reveal_cargo() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    assert!(!order(&mut s, id, Action::Attack(enemy)));
    assert_eq!(s.for_seat(0).units.len(), 1);
    let original = s.units[1].pos;
    s.units[1].pos = s.units[0].pos;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    assert_eq!(s.for_seat(0).units.len(), 2);
    s.units[1].pos = original;
    s.step();
    assert!(s.units[0].orders.is_empty());
}

#[test]
fn combat_respects_aim_ammo_and_protection() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    s.units[1].pos = s.units[0].pos;
    s.units[1].return_fire = true;
    let hp = s.units[1].hp;
    s.units[1].born = 1;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    advance(&mut s, HZ / 2 - 1);
    assert_eq!(s.units[0].shot, None);
    advance(&mut s, HZ / 2);
    assert!(s.units[0].shot.is_some());
    assert!(s.units[0].ammo[1] < s.units[0].data().weapons[1].ammo);
    assert_eq!(s.units[1].hp, hp);
}

#[test]
fn destruction_ejects_the_occupant_and_deactivates_the_building() {
    let mut s = skirmish();
    let pos = s.map().buildings[0].pos;
    let id = s.units[0].id;
    for u in &mut s.units {
        u.pos = pos;
        u.return_fire = true;
    }
    s.units[1].building = Some(0);
    s.buildings[0] = 1.;
    assert!(order(&mut s, id, Action::AttackBuilding(0)));
    advance(&mut s, 8 * HZ);
    assert_eq!(s.buildings[0], 0.);
    assert_eq!(s.units[1].building, None);
    assert!(!order(&mut s, id, Action::AttackBuilding(0)));
}

#[test]
fn computer_uses_real_cards_holds_flags_and_spends_income() {
    let mut s = State::default();
    s.bot(1);
    assert!(s.ready[1]);
    assert!(!s.units.is_empty());
    assert!(s.apply(0, Order::Ready));
    let opening = s.credits[1];
    for _ in 0..70 * HZ {
        s.bot(1);
        s.step();
    }
    assert!(s.scores[1] > 0);
    assert!(s.credits[1] < opening + INCOME);
    assert_eq!(s.scores[0], 0);
}

#[test]
fn finished_round_swaps_decks_and_clears_all_dynamic_data() {
    let mut s = skirmish();
    let decks = s.decks.clone();
    assert!(s.apply(0, Order::Forfeit));
    assert_eq!(s.winner, Some(1));
    assert!(s.apply(1, Order::Rematch));
    assert!(s.apply(0, Order::Rematch));
    assert!(s.units.is_empty());
    assert_eq!(s.credits, [START_CREDITS; 2]);
    assert_eq!(s.phase, Phase::Lobby);
    assert_eq!(s.team(0), 1);
    assert_eq!(s.decks[s.team(0)], decks[0]);
}

#[test]
fn unarmed_empty_transport_can_be_recalled_or_sold() {
    let mut s = State::default();
    assert!(s.apply(0, Order::Deck(catalog().starters[2].clone())));
    let (card, kind) = s.decks[0]
        .cards
        .iter()
        .enumerate()
        .find_map(|(i, c)| {
            c.transport
                .filter(|&id| catalog().units[id].weapons.is_empty())
                .map(|id| (i, id))
        })
        .unwrap();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card, pos }));
    s.apply(0, Order::Ready);
    s.apply(1, Order::Ready);
    let id = s.units[0].id;
    assert!(!order(&mut s, id, Action::Sell));
    assert!(order(&mut s, id, Action::Unload));
    assert!(order(&mut s, id, Action::Sell));
    assert!(order(&mut s, id, Action::Stop));
    let credits = s.credits[0];
    s.step();
    assert_eq!(s.credits[0], credits);
    assert!(order(&mut s, id, Action::Sell));
    s.step();
    assert_eq!(s.credits[0], credits + catalog().units[kind].cost);
    assert_eq!(s.units.len(), 1);
}

fn autoplay(map: usize, a: usize, b: usize) -> State {
    let mut s = State::default();
    assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
    for (seat, n) in [a, b].into_iter().enumerate() {
        assert!(s.apply(seat, Order::Deck(catalog().starters[n].clone())));
        s.bot(seat);
    }
    let mut max_units = 0;
    while s.phase == Phase::Playing {
        s.bot(0);
        s.bot(1);
        s.step();
        max_units = max_units.max(s.units.len());
        if s.tick.is_multiple_of(10 * HZ) {
            for u in &s.units {
                assert!(u.alive());
                assert!(
                    u.mounted.is_some()
                        || u.airborne()
                        || s.map().walkable(u.pos)
                        || u.building
                            .and_then(|id| s.building(id))
                            .is_some_and(|site| site.hp > 0.
                                && site.pos == u.pos
                                && u.path.is_empty()),
                    "{} {:?} outside navmesh on {} at {}",
                    u.kind,
                    u.pos,
                    map,
                    s.tick
                );
                assert!(u.mounted.is_none_or(|id| s.index(id).is_some()));
            }
        }
        assert!(s.tick <= s.duration());
    }
    eprintln!(
        "map {map}, decks {a} v {b}, t={}s, score {:?}, kills {:?}, peak units {max_units}",
        s.tick / HZ,
        s.scores,
        s.kills
    );
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.scores.iter().all(|s| *s > 0));
    s
}

#[test]
fn every_starter_has_a_legal_opening_on_all_five_maps() {
    for map in 0..maps::COUNT {
        for deck in &catalog().starters {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            assert!(s.apply(0, Order::Deck(deck.clone())));
            assert!(s.apply(0, Order::Starter));
            assert!(s.credits[0] >= 100);
            assert!(s.units.iter().all(|u| s.deployable(0, u.card, u.pos)));
            assert!(
                deck.groups[0]
                    .cards
                    .iter()
                    .all(|&i| s.remaining[0][i] < deck.cards[i].quantity)
            );
        }
    }
}

#[test]
#[ignore = "runs full-length authored battles, use --release"]
fn commanders_finish_each_authored_map() {
    for map in 0..maps::COUNT {
        autoplay(map, map % 4, 4 + map % 4);
    }
}

#[test]
#[ignore = "simulates each seat twice through the same deterministic round"]
fn skirmishes_replay_identically() {
    let s = autoplay(0, 0, 4);
    assert_eq!(s, autoplay(0, 0, 4));
}

#[test]
fn air_transport_cannot_strand_infantry_on_the_river() {
    let mut s = State::default();
    s.apply(0, Order::Deck(catalog().starters[3].clone()));
    let card = s.decks[0]
        .cards
        .iter()
        .position(|c| {
            c.transport
                .is_some_and(|t| catalog().units[t].category == "HEL")
        })
        .unwrap();
    let pos = s.map().entries[0][1];
    assert!(s.apply(0, Order::Buy { card, pos }));
    s.apply(0, Order::Ready);
    s.apply(1, Order::Ready);
    let id = s.units[0].id;
    let water = [-0.10, -0.15].map(|v| v * s.map().size);
    assert!(!s.map().walkable(water));
    s.units[0].pos = water;
    s.step();
    assert!(!order(&mut s, id, Action::Unload));
    s.units[0].hp = 0.;
    s.step();
    assert_eq!(s.units.len(), 1);
    assert!(s.units[0].mounted.is_none() && s.map().walkable(s.units[0].pos));
}

#[test]
fn group_moves_end_in_separate_walkable_positions_inside_the_chosen_zone() {
    let mut s = State::default();
    s.apply(0, Order::Starter);
    let ids = s
        .units
        .iter()
        .filter(|u| u.present())
        .map(|u| u.id)
        .collect::<Vec<_>>();
    let zone = &s.map().zones[5];
    assert!(s.apply(
        0,
        Order::Command {
            ids: ids.clone(),
            action: Action::AttackMove(zone.pos),
            queue: false
        }
    ));
    let mut destinations = Vec::new();
    for id in ids {
        let unit = &s.units[s.index(id).unwrap()];
        let p = *unit.path.last().unwrap_or_else(|| {
            panic!(
                "unit {id} failed from {:?} to {:?}, nearest ground {:?}",
                unit.pos,
                unit.orders,
                s.map().nearby_ground(zone.pos)
            )
        });
        assert!(inside(p, zone.pos, zone.size));
        assert!(s.map().walkable(p));
        assert!(destinations.iter().all(|&other| distance(other, p) > 5.));
        destinations.push(p);
    }
}

#[test]
fn mixed_selection_applies_special_orders_only_to_eligible_friendly_units() {
    let mut s = squad();
    let (carrier, infantry) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    let ids = [carrier, infantry];
    assert!(s.command(0, &ids, Action::Garrison(0), false));
    assert!(s.units[0].orders.is_empty());
    assert_eq!(s.units[1].orders, vec![Action::Garrison(0)]);
    let mut s = skirmish();
    let before = s.clone();
    let ids = [s.units[0].id, s.units[1].id];
    assert!(!s.command(0, &ids, Action::Stop, false));
    assert_eq!(s, before);
}

#[test]
fn return_fire_can_defend_without_canceling_a_move() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    let pos = s.units[0].pos;
    s.units[1].pos = pos;
    s.units[1].return_fire = true;
    assert!(order(&mut s, id, Action::ReturnFire(true)));
    let action = Action::Move([pos[0] + 500., pos[1]]);
    assert!(order(&mut s, id, action));
    advance(&mut s, HZ);
    assert!(s.units[0].shot.is_none());
    let before = s.units[0].pos;
    s.units[0].retaliate = Some(enemy);
    advance(&mut s, HZ);
    assert!(s.units[0].shot.is_some());
    assert_ne!(before, s.units[0].pos);
    assert_eq!(s.units[0].orders, vec![action]);
    s.units[1].pos = s.map().entries[1][1];
    s.step();
    assert!(s.units[0].retaliate.is_none());
}

#[test]
fn hidden_contacts_drop_their_chase_route_from_the_local_snapshot() {
    let mut s = skirmish();
    let (id, enemy) = (s.units[0].id, s.units[1].id);
    let pos = s.units[1].pos;
    s.units[1].pos = s.units[0].pos;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    s.units[0].path = vec![s.units[1].pos];
    s.units[1].pos = pos;
    assert!(s.apply(1, Order::Buy { card: 0, pos }));
    assert!(!s.deliveries.is_empty());
    let view = s.for_seat(0);
    assert!(view.units[0].orders.is_empty());
    assert!(view.units[0].path.is_empty());
    assert_eq!(view.units.len(), 1);
    assert!(view.deliveries.is_empty());
    assert_eq!(view.credits[1], 0);
    assert!(view.remaining[1].is_empty());
}

#[test]
fn lost_transmission_uses_a_single_timed_contestable_recovery() {
    let mut s = skirmish();
    // By the warning, the trailing team has advanced within reach of a relay.
    s.units[0].pos = [-0.30 * s.map().size, 0.];
    s.scores = [0, 43];
    s.tick = s.regulation() * 3 / 10 - 1;
    for u in &mut s.units {
        u.return_fire = true;
    }
    s.step();
    let site = s.relay.clone().unwrap();
    assert_eq!(site.opens, s.tick + 30 * HZ);
    assert_eq!(site.until, site.opens + 60 * HZ);
    s.units[0].pos = site.pos;
    advance(&mut s, 30 * HZ);
    assert_eq!(s.relay.as_ref().unwrap().held, 0);
    advance(&mut s, 10 * HZ);
    let prev = s.units[1].pos;
    s.units[1].pos = site.pos;
    advance(&mut s, 5 * HZ);
    assert!(s.relay.as_ref().unwrap().contested);
    assert_eq!(s.relay.as_ref().unwrap().held, 10 * HZ);
    s.units[1].pos = prev;
    advance(&mut s, 5 * HZ);
    assert_eq!(s.relay.as_ref().unwrap().recovered, Some(30));
    assert_eq!(s.scores, [30, 43]);
    advance(&mut s, 5 * HZ);
    assert!(s.relay.is_none());
}

#[test]
fn mathematically_locked_victory_counts_every_remaining_overtime_tick() {
    let mut s = playing();
    let bell = s.regulation();
    let last = (bell + 30 * HZ) / SCORE_TICKS;
    let value = s.map().zones.iter().map(|z| z.points).sum::<u32>();
    s.tick = bell - 2 * SCORE_TICKS - 1;
    s.scores = [0, (last - (s.tick + 1) / SCORE_TICKS) * value];
    s.step();
    assert_eq!(s.phase, Phase::Playing);
    advance(&mut s, SCORE_TICKS);
    assert_eq!(s.phase, Phase::Finished);
    assert_eq!(s.winner, Some(1));
}

#[test]
fn cpu_uses_the_full_role_based_deployment_budget_with_seeded_positions() {
    let mut a = State::default();
    let mut b = a.clone();
    b.rng = 200;
    a.bot(0);
    b.bot(0);
    let p = a
        .units
        .iter()
        .filter(|u| u.mounted.is_none())
        .map(|u| u.pos)
        .collect::<Vec<_>>();
    let q = b
        .units
        .iter()
        .filter(|u| u.mounted.is_none())
        .map(|u| u.pos)
        .collect::<Vec<_>>();
    assert_ne!(p, q);
    assert!(a.credits[0] < 100);
    for deck in &catalog().starters {
        for map in 0..maps::COUNT {
            let mut s = State::default();
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            assert!(s.apply(0, Order::Deck(deck.clone())));
            s.bot(0);
            assert!(s.units.len() >= 8 && s.units.iter().all(|u| s.deployable(0, u.card, u.pos)));
        }
    }
}

#[test]
fn kilometre_maps_keep_the_shared_travel_pace_on_open_ground() {
    let mut s = skirmish();
    let map = s.map();
    let u = &mut s.units[0];
    let start = (0..100)
        .map(|n| [-4700., -4000. + n as f32 * 80.])
        .find(|&p| map.walkable(p) && !map.road(p))
        .unwrap();
    u.pos = start;
    u.path = vec![[start[0] + 200., start[1]]];
    u.move_tick(map, false);
    let pace = u.data().road * (1. + 0.2 * u.data().veterancy_bonus * u.veterancy as f32);
    assert!((distance(start, u.pos) - pace * STEP).abs() < 0.001);
}

#[test]
fn repeating_slots_cycle_after_the_last_release_in_the_clip() {
    let mut s = skirmish();
    let enemy = s.units[1].id;
    let id = s.units[0].id;
    s.units[1].pos = s.units[0].pos;
    s.units[1].return_fire = true;
    s.units[1].born = 1;
    s.units[0].ammo[1] = 1;
    assert!(order(&mut s, id, Action::Attack(enemy)));
    advance(&mut s, HZ / 2);
    assert_eq!(s.units[0].ammo[1], s.units[0].data().weapons[1].ammo);
    assert!(s.units[0].timers[1] > 0.);
}

#[test]
fn additional_commanders_have_separate_income_orders_and_rematch_sides() {
    let mut s = State::default();
    let deck = catalog().starters[2].clone();
    assert!(!s.add_cpu(2, deck.clone(), 0));
    assert!(!s.add_cpu(0, deck.clone(), 3));
    assert!(!s.add_cpu(0, Deck::default(), 2));
    assert!(s.add_cpu(0, deck.clone(), 2));
    assert!(s.add_cpu(1, deck.clone(), 1));
    assert!(s.add_cpu(0, deck.clone(), 1));
    assert!(s.add_cpu(0, deck.clone(), 0));
    assert!(s.add_cpu(0, deck.clone(), 2));
    assert!(!s.add_cpu(0, deck.clone(), 2));
    assert_eq!(s.credits, [START_CREDITS; 2]);
    assert!(s.cpu.iter().all(|c| c.credits < START_CREDITS));
    let id = s.units.iter().find(|u| u.owner == 2).unwrap().id;
    assert!(!order(&mut s, id, Action::Stop));
    assert!(s.apply(0, Order::Starter));
    assert!(s.apply(0, Order::ResetPlan));
    assert!(s.units.iter().all(|u| u.owner >= 2));
    assert!(s.for_seat(1).units.iter().all(|u| u.team == 1));
    assert!(s.for_seat(1).cpu[0].remaining.is_empty());
    s.apply(0, Order::Ready);
    assert!(!s.add_cpu(1, deck.clone(), 1));
    s.apply(1, Order::Ready);
    s.step();
    assert!(s.units.iter().any(|u| u.owner == 2 && !u.orders.is_empty()));
    assert!(!order(&mut s, id, Action::Stop));
    let funds = s.cpu[0].credits;
    s.tick = INCOME_TICKS - 1;
    s.step();
    assert_eq!(s.cpu[0].credits, funds + INCOME);
    s.step();
    assert!(s.cpu[0].credits < funds + INCOME);
    assert!(s.deliveries.iter().any(|d| d.owner == 2));
    assert!(s.for_seat(0).deliveries.is_empty());
    advance(&mut s, 3 * HZ);
    assert!(s.units.iter().any(|u| u.owner == 2 && u.born > 0));
    s.apply(0, Order::Forfeit);
    s.apply(0, Order::Rematch);
    s.apply(1, Order::Rematch);
    assert_eq!(s.cpu.len(), 5);
    assert_eq!(s.cpu[0].team, 1);
    assert_eq!(s.cpu[0].deck, deck);
    assert!(s.units.iter().any(|u| u.owner == 2 && u.team == 1));
}

#[test]
#[ignore = "runs a five versus five skirmish to the end, use --release"]
fn all_ten_commanders_finish_and_field_their_own_cards() {
    let mut s = State::default();
    for team in 0..2 {
        for index in 0..4 {
            assert!(s.add_cpu(
                team,
                catalog().starters[team * 4 + index].clone(),
                index % 3
            ));
        }
    }
    let mut peak = 0;
    let mut seen = [false; 10];
    while s.phase != Phase::Finished {
        s.bot(0);
        s.bot(1);
        s.step();
        peak = peak.max(s.units.len());
        if s.tick.is_multiple_of(HZ) {
            for u in &s.units {
                seen[u.owner] = true;
                assert_eq!(s.side(u.owner), u.team);
                let c = s.account(u.owner).0.cards[u.card];
                assert!(u.kind == c.unit || Some(u.kind) == c.transport);
            }
            for seat in 0..2 {
                assert!(s.for_seat(seat).deliveries.iter().all(|d| d.owner == seat));
            }
        }
        assert!(s.tick <= s.duration());
    }
    eprintln!(
        "5v5, t={}s, score {:?}, kills {:?}, peak units {peak}",
        s.tick / HZ,
        s.scores,
        s.kills
    );
    assert_eq!(seen, [true; 10]);
    assert!(s.scores.iter().all(|&score| score > 0));
}

#[test]
fn armed_mechanized_carriers_escort_while_other_drivers_prioritize_travel() {
    let mut s = State::default();
    s.bot(0);
    s.bot(1);
    s.bot(0);
    s.bot(1);
    for team in 0..2 {
        let u = s
            .units
            .iter()
            .find(|u| {
                u.team == team
                    && s.units.iter().any(|v| v.mounted == Some(u.id))
                    && !u.data().weapons.is_empty()
            })
            .unwrap();
        if team == 0 {
            assert!(matches!(u.orders.first(), Some(Action::AttackMove(_))));
        } else {
            assert!(matches!(u.orders.first(), Some(Action::Move(_))));
        }
    }
}

#[test]
fn persistent_trench_survives_exit_reuse_and_destruction() {
    let mut s = squad();
    let (carrier, id) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    assert!(!order(&mut s, carrier, Action::DigIn));
    let pos = s.units[1].pos;
    let b = s.map().buildings.len();
    s.units[1].heading = 0.;
    assert!(order(&mut s, id, Action::DigIn));
    advance(&mut s, 10 * HZ);
    assert!(order(&mut s, id, Action::Stop));
    advance(&mut s, 30 * HZ);
    assert_eq!(s.buildings.len(), b);
    assert!(order(&mut s, id, Action::DigIn));
    assert!(!s.command(0, &[id], Action::Move(pos), true));
    advance(&mut s, 30 * HZ);
    let site = s.building(b).unwrap();
    assert!(site.defensive && !site.heavy);
    assert_eq!(site.size, [8., 4.]);
    assert_eq!(site.max_hp, 126.);
    assert_eq!(site.capacity, 2);
    assert_eq!(s.building_at([pos[0], pos[1] + 3.5]), Some(b));
    assert_ne!(s.building_at([pos[0] + 3.5, pos[1]]), Some(b));
    assert!(order(&mut s, id, Action::Ungarrison));
    advance(&mut s, 2 * HZ - 1);
    assert_eq!(s.units[1].building, Some(b));
    s.step();
    assert!(s.units[1].building.is_none() && !s.units[1].dug_in);
    assert!(s.map().walkable(s.units[1].pos) && !site.contains(s.units[1].pos));
    assert_eq!(s.building_at(pos), Some(b));
    let mut second = s.units[1].clone();
    second.id = s.next_id;
    s.next_id += 1;
    s.units.push(second);
    assert!(s.command(0, &[id, s.next_id - 1], Action::Garrison(b), false));
    advance(&mut s, 3 * HZ);
    assert!(
        s.units[1..]
            .iter()
            .all(|u| u.building == Some(b) && u.dug_in)
    );
    let mut third = s.units[1].clone();
    third.id = s.next_id;
    third.building = None;
    third.dug_in = false;
    s.next_id += 1;
    s.units.push(third);
    let last = s.units.last().unwrap().id;
    assert!(!order(&mut s, last, Action::Garrison(b)));
    s.buildings[b] = 1.;
    assert!(order(&mut s, carrier, Action::AttackBuilding(b)));
    advance(&mut s, 20 * HZ);
    assert_eq!(s.buildings[b], 0.);
    assert_ne!(s.building_at(pos), Some(b));
    assert!(s.units.iter().all(|u| u.building.is_none() && !u.dug_in));
    assert!(!order(&mut s, id, Action::Garrison(b)));
    s.apply(0, Order::Forfeit);
    s.apply(0, Order::Rematch);
    s.apply(1, Order::Rematch);
    assert!(s.defenses.is_empty());
    assert_eq!(s.buildings.len(), b);
}

#[test]
fn tagged_heavy_squads_have_slower_entry_and_single_occupancy() {
    let mut s = squad();
    let mut data = s.units[1].data().clone();
    data.weapons[0].tags.push("heavy".into());
    assert_eq!(data.entry_ticks(), 5 * HZ);
    let b = s.buildings.len();
    let site = Defense {
        pos: s.units[0].pos,
        heading: 0.,
        heavy: data.heavy_squad(),
    };
    s.defenses.push(site);
    s.buildings.push(site.max_hp());
    let site = s.building(b).unwrap();
    assert_eq!(site.capacity, 1);
    assert_eq!(site.size, [6., 6.]);
    assert_eq!(site.max_hp, 127.);
}

#[test]
fn private_human_slots_vote_control_and_redeploy_on_the_other_side() {
    let mut s = State::default();
    let decks = &catalog().starters;
    assert!(s.add_cpu(1, decks[6].clone(), 2));
    assert!(s.add_guest(0, decks[3].clone()));
    assert!(s.add_guest(1, decks[7].clone()));
    assert_eq!(s.human_seats(), vec![0, 1, 3, 4]);
    assert!(!s.apply(2, Order::Ready));
    assert!(!s.apply(usize::MAX, Order::Ready));
    assert_eq!(s.for_seat(2), State::default());
    assert_eq!(s.for_seat(usize::MAX), State::default());
    assert!(!s.apply(
        3,
        Order::Setup {
            map: 2,
            difficulty: 0
        }
    ));
    assert!(s.apply(3, Order::Deck(decks[2].clone())));
    assert!(s.apply(3, Order::Group(0)));
    assert!(s.apply(3, Order::ResetPlan));
    let p = s.map().entries[0][0];
    assert!(s.apply(0, Order::Buy { card: 0, pos: p }));
    assert!(s.apply(3, Order::Buy { card: 0, pos: p }));
    let mine = s.units.iter().find(|u| u.owner == 3).unwrap().id;
    let ally = s.units.iter().find(|u| u.owner == 0).unwrap().id;
    let command = |id| Order::Command {
        ids: vec![id],
        action: Action::Move(p),
        queue: false,
    };
    assert!(!s.apply(3, command(ally)));
    assert!(!s.apply(0, command(mine)));
    assert!(s.apply(3, command(mine)));
    assert!(s.apply(3, Order::Ready));
    assert!(!s.apply(3, Order::ResetPlan));
    assert!(!s.apply(
        0,
        Order::Setup {
            map: 2,
            difficulty: 0
        }
    ));
    assert!(!s.add_guest(0, decks[0].clone()));
    let view = s.for_seat(3);
    assert!(view.ready[1]);
    assert_eq!(view.team(1), 0);
    assert_eq!(view.decks[0], decks[2]);
    assert_eq!(view.credits[0], s.cpu[1].credits);
    assert_eq!(view.remaining[0], s.cpu[1].remaining);
    assert_eq!(view.units[view.index(mine).unwrap()].owner, 0);
    assert_eq!(view.units[view.index(ally).unwrap()].owner, 3);
    assert!(s.apply(0, Order::Ready));
    assert!(s.apply(1, Order::Ready));
    assert_eq!(s.phase, Phase::Lobby);
    assert!(s.apply(4, Order::Ready));
    assert_eq!(s.phase, Phase::Playing);
    let dest = s.map().zones[0].pos;
    assert!(s.apply(3, Order::Buy { card: 1, pos: dest }));
    let guest = s.for_seat(3);
    assert_eq!(guest.deliveries[0].owner, 0);
    assert!(s.for_seat(0).deliveries.is_empty());
    let before = s.cpu[1].credits;
    s.step();
    assert_eq!(s.cpu[1].credits, before);
    assert!(s.apply(3, Order::Forfeit));
    assert_eq!(s.winner, Some(1));
    for seat in [0, 1, 4] {
        assert!(s.apply(seat, Order::Rematch));
    }
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.apply(3, Order::Rematch));
    assert_eq!(s.phase, Phase::Lobby);
    assert_eq!(s.team(3), 1);
    assert_eq!(s.for_seat(3).team(1), 1);
    assert_eq!(s.for_seat(3).decks[1], decks[2]);
    assert_eq!(s.cpu[1].credits, START_CREDITS);
    assert_eq!(s.human_seats(), vec![0, 1, 3, 4]);
    assert!(s.units.iter().all(|u| u.owner == 2));
}
#[test]
fn all_ten_humans_deploy_and_vote_independently() {
    let mut s = State::default();
    for i in 0..8 {
        assert!(s.add_guest(i % 2, catalog().starters[i].clone()));
    }
    assert!(!s.add_guest(1, catalog().starters[0].clone()));
    assert_eq!(s.human_seats().len(), 10);
    for seat in s.human_seats() {
        assert!(s.apply(seat, Order::Starter), "seat {seat}");
        assert!(s.apply(seat, Order::Ready));
    }
    assert_eq!(s.phase, Phase::Playing);
    assert!(s.cpu.iter().all(|c| c.human && c.ready && c.credits < 500));
    s.step();
    assert!(s.deliveries.is_empty());
    assert!(s.units.iter().all(|u| u.orders.is_empty()));
    s.tick = s.regulation() - 1;
    s.step();
    assert_eq!(s.phase, Phase::Finished);
    assert!(s.cpu.iter().all(|c| !c.ready));
}

#[test]
fn a_squad_walks_to_the_landmark_door_and_leaves_on_the_street() {
    let mut s = squad();
    let (carrier, passenger) = (s.units[0].id, s.units[1].id);
    assert!(order(&mut s, carrier, Action::Unload));
    let site = s.map().buildings[0].pos;
    let p = s.map().nearby_ground(site).unwrap();
    let start = [p[0] + (p[0] - site[0]) * 0.5, p[1] + (p[1] - site[1]) * 0.5];
    s.units[1].pos = start;
    assert!(order(&mut s, passenger, Action::Garrison(0)));
    assert_eq!(s.units[1].path.last(), Some(&p));
    advance(&mut s, 15 * HZ);
    assert_eq!(s.units[1].building, Some(0));
    assert!(order(&mut s, passenger, Action::Ungarrison));
    advance(&mut s, 4 * HZ);
    assert!(s.map().walkable(s.units[1].pos));
    assert!(distance(s.units[1].pos, site) < 80.);
}
