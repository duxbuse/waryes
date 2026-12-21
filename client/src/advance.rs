//! Optional solo time compression. Keep the manual speed and replay controls
//! independent. Only filtered player snapshots participate in stop decisions.
use super::*;
use isle_rules::SCORE_TICKS;

fn final_push(s: &State) -> bool {
    s.tick + 3 * 60 * HZ >= s.regulation()
        || s.scores.iter().any(|&score| score * 10 >= s.goal() * 9)
}

// Losing a plan can mean the destination became unavailable. Only infer
// causes from the filtered snapshot, particularly when a target vanishes.
fn interruption(next: &State, u: &Unit, finished: Command) -> Option<&'static str> {
    match finished {
        Command::Mount(id) if u.mounted != Some(id) => {
            let full = next
                .units
                .iter()
                .find(|v| v.id == id)
                .is_some_and(|carrier| {
                    next.units.iter().filter(|v| v.mounted == Some(id)).count()
                        >= catalog().units[carrier.kind].capacity as usize
                });
            Some(if full {
                "Transport full"
            } else {
                "Pickup failed"
            })
        }
        Command::Garrison(id) if u.building != Some(id) => {
            Some(if next.buildings.get(id) == Some(&0.) {
                "Building destroyed"
            } else {
                "Garrison failed"
            })
        }
        Command::Attack(id) => Some(if next.units.iter().any(|v| v.id == id) {
            "Attack interrupted"
        } else {
            "Contact lost"
        }),
        Command::AttackBuilding(id) if next.buildings.get(id) != Some(&0.) => {
            Some("Attack interrupted")
        }
        Command::Move(p) | Command::AttackMove(p) | Command::Fast(p) | Command::Reverse(p)
            if !u.plane() && u.pos != p && !next.completed_occupied_waypoint(u, finished) =>
        {
            Some("Route interrupted")
        }
        Command::Ungarrison if u.building.is_some() => Some("Exit blocked"),
        _ => None,
    }
}

/// Compare edges, not persistent conditions. Re-engaging after a contact or
/// capture should not immediately stop on the same unit or held flag.
fn decision(
    before: &State,
    next: &State,
    selected: &[u32],
) -> Option<(&'static str, Option<Point>)> {
    let team = next.team(0);
    if next.phase != Phase::Playing {
        return Some(("Battle over", None));
    }
    if next.overtime && !before.overtime {
        return Some(("Overtime", None));
    }
    if !final_push(before) && final_push(next) {
        return Some(("Final push", None));
    }
    // Save one observed location, never a unit ID to track after contact is
    // lost. Prefer a confirmed strike to the muzzle of the firing unit.
    if let Some(report) = next
        .combat
        .iter()
        .filter(|e| e.tick > before.tick)
        .max_by_key(|e| e.impact.map(|hit| hit.outcome))
    {
        let pos = report
            .impact
            .map(|i| i.pos)
            .or_else(|| report.source.map(|s| s.unit.pos));
        return Some(("Weapons fire", pos));
    }
    if let Some(zone) = before.zones.iter().zip(&next.zones).position(|(a, b)| {
        a.owner != b.owner
            || (!a.contested && b.contested)
            || (b.capturing.is_some() && a.capturing != b.capturing)
    }) {
        return Some(("Flag activity", Some(next.map().zones[zone].pos)));
    }
    if before.relay.is_none()
        && let Some(relay) = &next.relay
    {
        return Some(("Relay announced", Some(relay.pos)));
    }
    if next.deliveries.len() < before.deliveries.len() {
        // A delivery's requested destination can be far from its entry gate.
        let gate = before
            .deliveries
            .iter()
            .filter(|d| d.tick <= next.tick)
            .min_by_key(|d| d.tick)
            .map(|d| next.map().entries[d.team][d.gate]);
        return Some(("Reinforcements at gate", gate));
    }
    let mut previous = before.units.iter().peekable();
    let mut completion = None;
    for u in &next.units {
        while previous.next_if(|v| v.id < u.id).is_some() {}
        let old = previous.peek().filter(|v| v.id == u.id && v.present());
        if u.team != team && u.present() && old.is_none() {
            return Some(("New contact", Some(u.pos)));
        }
        if u.owner == team
            && let Some(prior) = old
        {
            if u.routing && !prior.routing {
                return Some(("Unit routing", Some(u.pos)));
            }
            if prior.orders.is_empty()
                || prior.orders.first() == u.orders.first()
                || !selected.contains(&u.id)
            {
                continue;
            }
            // A frame can span multiple waypoints. Check the final goal,
            // or an interrupted attack/entry with a follow-up still active.
            let ended = if u.orders.is_empty() {
                prior.orders.last()
            } else {
                prior.orders.first().filter(|a| {
                    matches!(
                        a,
                        Command::Attack(_) | Command::AttackBuilding(_) | Command::Garrison(_)
                    )
                })
            };
            if let Some(&action) = ended {
                // When both are selected, only the squad can confirm boarding.
                // The carrier may finish its approach while the squad walks on.
                if matches!(action, Command::Pickup(id) if selected.contains(&id)) {
                    continue;
                }
                if let Some(reason) = interruption(next, u, action) {
                    return Some((reason, Some(u.pos)));
                }
                if u.orders.is_empty() {
                    // Give another selected unit's failed pickup priority.
                    let why = if u.mounted.is_some() {
                        "Boarded transport"
                    } else {
                        "Order complete"
                    };
                    completion.get_or_insert((why, Some(u.pos)));
                }
            }
        }
    }
    completion
}

impl Game {
    pub(super) fn stop_advance(&mut self) {
        if self.advancing {
            self.advancing = false;
            self.speed = 1;
        }
    }

    pub(super) fn toggle_advance(&mut self) {
        if self.advancing {
            self.stop_advance();
        } else if self.room == Room::Practice
            && self.can_order()
            && self.state().phase == Phase::Playing
            && !self.paused
        {
            if self.advance_focus.take().is_some() {
                self.notice_time = 0.;
            }
            self.advancing = true;
            self.speed = 8;
        }
    }

    pub(super) fn check_advance(&mut self, next: &State) {
        if self.advancing
            && let Some((why, pos)) = decision(&self.view.state, next, &self.selected)
        {
            self.stop_advance();
            if next.phase == Phase::Playing {
                self.message(&format!("1×   ·   {why}"));
                self.advance_focus = pos;
                self.notice_time = if pos.is_some() { 3.5 } else { 1.5 };
            }
        }
    }

    pub(super) fn stakes(&self) -> Option<String> {
        let s = self.state();
        if s.phase != Phase::Playing || !final_push(s) {
            return None;
        }
        let us = self.team();
        let gap = s.scores[us] as i32 - s.scores[1 - us] as i32;
        let lead = match gap.cmp(&0) {
            std::cmp::Ordering::Equal => "Tied".into(),
            std::cmp::Ordering::Greater => format!("Ahead {gap}"),
            std::cmp::Ordering::Less => format!("Behind {}", -gap),
        };
        let mut rate = [0; 2];
        for (zone, control) in self.map().zones.iter().zip(&s.zones) {
            if let Some(owner) = control.owner
                && !control.contested
                && control.capturing.is_none()
            {
                rate[owner] += zone.points;
            }
        }
        Some(format!(
            "{lead} · +{} vs +{} / {}s",
            rate[us],
            rate[1 - us],
            SCORE_TICKS / HZ
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening() -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.perform(Action::Advance);
        assert!(g.advancing && g.speed == 8);
        g
    }

    #[test]
    fn boarding_stops_advance_with_the_selected_squads_actual_outcome() {
        for full in [true, false] {
            let mut game = Game::default();
            game.launch(Room::Practice);
            game.perform(Action::Vote);
            let (id, carrier) = game
                .state()
                .units
                .iter()
                .find_map(|u| u.mounted.map(|c| (u.id, c)))
                .unwrap();
            game.perform(Action::Select(carrier));
            game.perform(Action::Command(Command::Unload));
            game.perform(Action::Select(id));
            let sim = game.sim.as_mut().unwrap();
            let truck = sim.units.iter_mut().find(|u| u.id == carrier).unwrap();
            let capacity = catalog().units[truck.kind].capacity;
            truck.pos = [-8100., 0.];
            let squad = sim.units.iter_mut().find(|u| u.id == id).unwrap();
            squad.pos = [if full { -8400. } else { -8101. }, 0.];
            let passenger = squad.clone();
            game.sync();
            game.target([-8100., 0.], false, Some(carrier));
            assert_eq!(game.unit(id).unwrap().orders, [Command::Mount(carrier)]);
            if full {
                // Another squad takes the last seat during the approach.
                let sim = game.sim.as_mut().unwrap();
                for _ in 0..capacity {
                    sim.units.push(Unit {
                        id: sim.next_id,
                        pos: [-8100., 0.],
                        mounted: Some(carrier),
                        ..passenger.clone()
                    });
                    sim.next_id += 1;
                }
            }
            game.perform(Action::Advance);
            assert!(game.advancing);
            for _ in 0..8 {
                game.sim.as_mut().unwrap().step();
            }
            game.sync_frame();
            let unit = game.unit(id).unwrap();
            assert_eq!(unit.mounted, (!full).then_some(carrier));
            assert_eq!(game.speed, 1);
            assert_eq!(game.advance_focus, Some(unit.pos));
            let expected = if full {
                "Transport full"
            } else {
                "Boarded transport"
            };
            assert!(game.notice.contains(expected), "{}", game.notice);
        }
    }

    #[test]
    fn occupied_waypoint_is_a_completion_only_at_the_edge_of_friendly_traffic() {
        let game = opening();
        let mut next = game.view.state.clone();
        let mut tank = next
            .units
            .iter()
            .find(|u| u.owner == 0 && u.present() && catalog().units[u.kind].category == "TNK")
            .unwrap()
            .clone();
        tank.pos = [-8100., 0.];
        tank.orders.clear();
        tank.path.clear();
        let mut ally = tank.clone();
        ally.id = next.next_id;
        ally.pos = [-8090., 0.];
        let goal = ally.pos;
        next.units = vec![tank.clone(), ally];
        let mut before = next.clone();
        before.units[0].orders.push(Command::Fast(goal));
        assert_eq!(
            decision(&before, &next, &[tank.id]),
            Some(("Order complete", Some(tank.pos)))
        );
        next.units[1].team = 1;
        assert_eq!(
            interruption(&next, &tank, Command::Fast(goal)),
            Some("Route interrupted")
        );
        next.units[1].team = 0;
        tank.pos[0] -= 100.;
        assert_eq!(
            interruption(&next, &tank, Command::Fast(goal)),
            Some("Route interrupted")
        );
    }

    #[test]
    fn failed_pickup_takes_priority_over_a_group_members_arrival() {
        let mut game = opening();
        let mut next = game.view.state.clone();
        let ids: Vec<_> = next
            .units
            .iter()
            .filter(|u| u.owner == 0 && u.present())
            .take(2)
            .map(|u| u.id)
            .collect();
        game.selected = ids.clone();
        let mut pickup_pos = None;
        for (index, &id) in ids.iter().enumerate() {
            let prior = game
                .view
                .state
                .units
                .iter_mut()
                .find(|u| u.id == id)
                .unwrap();
            prior.orders = vec![if index == 0 {
                Command::Move(prior.pos)
            } else {
                pickup_pos = Some(prior.pos);
                Command::Mount(999)
            }];
            next.units
                .iter_mut()
                .find(|u| u.id == id)
                .unwrap()
                .orders
                .clear();
        }
        game.check_advance(&next);
        assert_eq!(game.advance_focus, pickup_pos);
        assert!(game.notice.contains("Pickup failed"));
    }

    #[test]
    fn failed_destinations_and_lost_contacts_focus_the_selected_unit() {
        let g = opening();
        let mut before = g.view.state.clone();
        let i = before
            .units
            .iter()
            .position(|u| u.owner == 0 && u.present())
            .unwrap();
        let next_unit = before.units[i].clone();
        let id = next_unit.id;
        let mut next = before.clone();
        next.units[i].orders.clear();
        next.buildings[0] = 0.;
        for (action, reason) in [
            (Command::Garrison(0), "Building destroyed"),
            (Command::Mount(999), "Pickup failed"),
            (Command::Move([0., 0.]), "Route interrupted"),
            (Command::Attack(999), "Contact lost"),
        ] {
            before.units[i].orders = vec![action];
            assert_eq!(
                decision(&before, &next, &[id]),
                Some((reason, Some(next_unit.pos)))
            );
            assert!(decision(&before, &next, &[]).is_none());
        }
        // A target vanishes from the filtered view while the squad
        // continues with its next waypoint. Never refocus the hidden enemy.
        let mut enemy = next_unit.clone();
        enemy.id = 999;
        enemy.team = 1;
        enemy.owner = 1;
        enemy.pos = [950., 0.];
        before.units.push(enemy);
        let movement = Command::Move([0., 0.]);
        before.units[i].orders = vec![Command::Attack(999), movement];
        next.units[i].orders = vec![movement];
        assert_eq!(
            decision(&before, &next, &[id]),
            Some(("Contact lost", Some(next_unit.pos)))
        );
    }

    #[test]
    fn new_contact_restores_normal_speed_before_the_next_input() {
        let mut g = opening();
        let mut next = g.view.state.clone();
        next.tick += 8;
        g.check_advance(&next);
        assert_eq!(g.speed, 8);
        let mut contact = next.units[0].clone();
        contact.team = 1;
        contact.owner = 1;
        contact.id = 999;
        next.units.push(contact);
        let pos = next.units.last().unwrap().pos;
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        assert!(g.notice.contains("contact"));
        assert_eq!(g.advance_focus, Some(pos));
        g.perform(Action::Advance);
        assert!(g.advance_focus.is_none() && g.notice_time <= 0.);
    }

    #[test]
    fn hidden_host_activity_does_not_trigger_a_stop() {
        let mut g = opening();
        let near = g.view.state.units[0].pos;
        let s = g.sim.as_mut().unwrap();
        let enemy = s
            .units
            .iter_mut()
            .find(|u| u.team == 1 && u.present())
            .unwrap();
        let id = enemy.id;
        enemy.pos[0] += 2.;
        s.tick += 8;
        g.sync_frame();
        assert!(g.unit(id).is_none());
        assert_eq!(g.speed, 8);
        let s = g.sim.as_mut().unwrap();
        s.units.iter_mut().find(|u| u.id == id).unwrap().pos = near;
        s.tick += 8;
        g.sync_frame();
        assert!(g.unit(id).is_some());
        assert_eq!(g.speed, 1);
    }

    #[test]
    fn accepted_orders_stop_auto_but_preserve_manual_speed() {
        let mut g = opening();
        g.perform(Action::Command(Command::Stop));
        assert_eq!(g.speed, 1);
        g.perform(Action::Speed);
        g.perform(Action::Command(Command::Stop));
        assert_eq!(g.speed, 2);
    }

    #[test]
    fn routine_scoring_keeps_running_but_a_contest_or_new_ownership_stops() {
        let mut g = opening();
        g.view.state.zones[0].owner = Some(0);
        let mut next = g.view.state.clone();
        next.scores[0] += 1;
        g.check_advance(&next);
        assert_eq!(g.speed, 8);
        next.zones[0].contested = true;
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        assert_eq!(g.advance_focus, Some(g.map().zones[0].pos));
        g.perform(Action::Advance);
        next.zones[0].contested = false;
        next.zones[1].owner = Some(0);
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
    }

    #[test]
    fn new_fire_arrivals_and_relays_are_decision_points() {
        let mut g = opening();
        g.view.state.tick = 50;
        let mut next = g.view.state.clone();
        next.tick += 8;
        let shot = |tick| isle_rules::CombatEvent {
            tick,
            id: 1,
            source: Some(isle_rules::Launch {
                unit: isle_rules::CombatUnit::from(&next.units[0]),
                slot: 0,
            }),
            impact: None,
        };
        next.combat.push(shot(50));
        g.check_advance(&next);
        assert_eq!(g.speed, 8);
        next.combat.push(shot(51));
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        assert_eq!(g.advance_focus, Some(next.units[0].pos));
        g.perform(Action::Advance);
        next.combat.clear();
        let relay = [4900., 1000.];
        next.relay = Some(isle_rules::Relay {
            pos: relay,
            ..default()
        });
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        assert_eq!(g.advance_focus, Some(relay));
        g.perform(Action::Advance);
        next.relay = None;
        g.view.state.deliveries.push(default());
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        assert_eq!(g.advance_focus, Some(g.map().entries[0][0]));
        assert!(g.notice.contains("Reinforcements at gate"));
    }

    #[test]
    fn solo_compression_never_replaces_pause_online_or_replay_controls() {
        let mut g = opening();
        g.perform(Action::Pause);
        assert!(g.paused && !g.advancing);
        g.perform(Action::Advance);
        assert_eq!(g.speed, 1);
        g.perform(Action::Pause);
        g.room = Room::Online;
        g.perform(Action::Advance);
        assert_eq!(g.speed, 1);
        g.room = Room::Practice;
        g.history.cursor = Some(0);
        g.perform(Action::Advance);
        assert_eq!(g.speed, 1);
    }

    #[test]
    fn late_stakes_use_our_seat_and_exclude_contested_and_changing_flags() {
        let mut g = opening();
        let mut next = g.view.state.clone();
        next.tick = next.regulation() - 60 * HZ;
        g.check_advance(&next);
        assert_eq!(g.speed, 1);
        next.zones[0].owner = Some(0);
        next.zones[1].owner = Some(1);
        next.zones[1].contested = true;
        next.zones[2].owner = Some(1);
        next.zones[2].capturing = Some(0);
        next.scores = [900, 915];
        g.view.state = next;
        assert_eq!(g.stakes().as_deref(), Some("Behind 15 · +1 vs +0 / 4s"));
        g.room = Room::Guest;
        assert_eq!(g.stakes().as_deref(), Some("Ahead 15 · +0 vs +1 / 4s"));
    }

    #[test]
    fn practice_runs_eight_normal_steps_then_resets_when_selected_orders_finish() {
        let mut g = opening();
        let id = g.selected[0];
        g.selected = vec![id];
        let sim = g.sim.as_mut().unwrap();
        let actor = sim.units.iter_mut().find(|u| u.id == id).unwrap();
        actor.orders = vec![Command::Move(actor.pos)];
        g.sync();
        let mut expected = g.sim.as_ref().unwrap().clone();
        for _ in 0..8 {
            expected.bot(1);
            expected.step();
        }
        let mut app = App::new();
        app.insert_resource(g).add_systems(Update, practice);
        app.update();
        let game = app.world().resource::<Game>();
        assert_eq!(game.view.state, expected.for_seat(0));
        assert_eq!(game.speed, 1);
        assert!(game.notice.contains("Order complete"), "{}", game.notice);
        assert_eq!(game.advance_focus, Some(game.unit(id).unwrap().pos));
    }
}
