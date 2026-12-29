#[cfg(test)]
mod reliability;

use super::*;
use order_feedback::{OrderVoice, Response};
use std::time::{Duration, Instant};

#[test]
fn formation_feedback_follows_the_middle_of_the_line_after_units_swap_flanks() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let center = g.map().entries[0][1];
    let slots = [0., -35., 35.]
        .into_iter()
        .zip(&g.selected)
        .map(|(z, &id)| (id, [center[0], z]))
        .collect();
    assert!(g.order(Order::Formation {
        queue: false,
        movement: Travel::Normal,
        slots
    }));
    assert_eq!(g.order_feedback.pulse.unwrap().pos, center);
}

#[test]
fn a_queued_move_reports_its_position_in_the_selected_units_plan() {
    let mut game = Game::default();
    game.launch(Room::Practice);
    game.perform(Action::Starter);
    game.selected.truncate(1);
    let p = game.ground(game.field_rect().center());
    game.issue(Command::Move(p), false);
    assert_eq!(game.order_feedback.new, Some(Response::Accepted));
    assert!(game.order_feedback.pulse.is_some());
    game.order_feedback.advance(0.1);
    game.issue(Command::Move(p), true);
    assert!(game.notice.contains("2 orders"), "{}", game.notice);
    assert_eq!(game.order_feedback.new, Some(Response::Queued));
}

#[test]
fn order_voice_follows_the_accepted_lead_unit_for_one_frame() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    assert!(g.order_feedback.voice.is_none());
    g.selected.truncate(2);
    assert_eq!(g.selected.len(), 2);
    let kind = g.unit(g.selected[0]).unwrap().kind;
    let dest = g.map().zones[0].pos;
    g.issue(Command::Move(dest), false);
    assert!(g.order_feedback.voice.is_none());
    g.perform(Action::Vote);
    g.issue(Command::Move(dest), false);
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Move)));
    g.order_feedback.advance(0.01);
    assert!(g.order_feedback.voice.is_none());
    g.issue(Command::Move(dest), true);
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Move)));
    g.issue(Command::Stop, false);
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Copy)));
    g.issue_selection(Order::ToggleFire(g.selected.clone()));
    assert!(g.order_feedback.voice.is_none());

    // A formation preview dropped one unreachable slot.
    assert!(g.order(Order::Formation {
        movement: Travel::Fast,
        queue: false,
        slots: vec![(g.selected[0], dest)],
    }));
    assert!(g.order_feedback.voice.is_none());
}

#[test]
fn sortie_voice_uses_the_lead_pilot_before_the_hangar_empties() {
    for group in [false, true] {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let cards = g
            .deck()
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| catalog().units[c.unit].category == "AIR")
            .map(|(i, _)| i)
            .take(if group { 2 } else { 1 })
            .collect::<Vec<_>>();
        for &card in &cards {
            assert!(g.order(Order::BuyPlane(card)));
            assert!(g.order_feedback.voice.is_none());
        }
        g.perform(Action::Vote);
        let mut ids: Vec<_> = g.state().hangar.iter().rev().map(|a| a.id).collect();
        let kind = g.deck().cards[*cards.last().unwrap()].unit;
        let pos = [0., 0.];
        let movement = Travel::Fast;
        let order = if group {
            assert_eq!(ids.len(), 2);
            Order::LaunchPlanes {
                ids,
                pos,
                gate: None,
                movement,
            }
        } else {
            Order::Relaunch {
                id: ids.pop().unwrap(),
                pos,
                gate: None,
                movement,
            }
        };
        assert!(g.order(order.clone()));
        assert!(g.state().hangar.is_empty());
        assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Move)));
        assert!(!g.order(order));
        assert!(g.order_feedback.voice.is_none());
    }
}

#[test]
fn freight_voice_confirms_booking_then_moves_only_on_dispatch() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let stop = &isle_rules::freight_line(g.state().map_id, g.team())
        .unwrap()
        .stops[0];
    g.sim.as_mut().unwrap().zones[stop.flag].owner = Some(g.team());
    g.sync();
    let item = Reinforcement {
        card: 0,
        pos: stop.exit,
        gate: None,
        movement: Travel::Fast,
    };
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "works_armoured_train")
        .unwrap();
    assert!(g.order(Order::RailTo {
        station: 0,
        batch: vec![item],
    }));
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Copy)));
    assert!(g.order(Order::RefundTrain));
    assert!(g.order_feedback.voice.is_none());
    assert!(g.order(Order::Rail(vec![item])));
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Copy)));
    assert!(g.order(Order::SendTrain));
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Move)));
    assert!(!g.order(Order::SendTrain));
    assert!(g.order_feedback.voice.is_none());
}

#[test]
fn attack_voice_comes_from_the_shooter_and_a_refusal_silences_it() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let action = Command::AttackGround(g.map().zones[0].pos);
    let (id, kind) = g
        .controlled_selection()
        .find(|u| g.state().may_order(u, action))
        .map(|u| (u.id, u.kind))
        .unwrap();
    g.selected = vec![id];
    g.issue(action, false);
    assert_eq!(g.order_feedback.voice, Some((kind, OrderVoice::Attack)));
    g.issue(Command::Attack(id), false);
    assert_eq!(g.order_feedback.new, Some(Response::Rejected));
    assert!(g.order_feedback.voice.is_none());
    g.issue(Command::Stop, false);
    assert!(g.order_feedback.voice.is_none());
}

#[test]
fn an_unanswered_ticket_never_confirms_or_claims_a_host_refusal() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let destination = Some([52., 61.]);
    g.pending_orders.push(PendingOrder {
        ticket: 41,
        label: "Move destination",
        first_order: Some(15),
        sent: Instant::now(),
        deployment: false,
        destination,
        queued: false,
        single: Some(9),
        voice: Some((2, OrderVoice::Move)),
        requested: 1,
        dismount: None,
    });
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    assert!(g.order_feedback.pulse.is_none());
    g.pending_orders[0].sent -= Duration::from_secs(4);
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Unconfirmed));
    assert!(g.order_feedback.voice.is_none());
    assert_eq!(g.order_feedback.pulse.map(|p| p.pos), destination);
    assert!(g.pending_orders.is_empty());
    assert!(g.notice.contains("No confirmation"));
    assert!(g.history.first_order.is_none());
}

#[test]
fn host_receipts_confirm_once_and_coalesced_refusals_take_priority() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let order = |ticket| PendingOrder {
        ticket,
        label: "Move destination",
        first_order: Some(10),
        sent: Instant::now(),
        deployment: false,
        destination: Some([ticket as f32, 0.]),
        queued: false,
        single: Some(9),
        voice: Some((2, OrderVoice::Move)),
        requested: 1,
        dismount: None,
    };
    g.pending_orders.push(order(1));
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    g.view.receipts = serde_json::from_str(r#"{"newest":1,"seen":1,"accepted":1}"#).unwrap();
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Accepted));
    assert_eq!(g.order_feedback.voice, Some((2, OrderVoice::Move)));
    g.order_feedback.advance(1. / 60.);
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    g.pending_orders.extend([order(2), order(3)]);
    g.view.receipts = serde_json::from_str(r#"{"newest":3,"seen":7,"accepted":5}"#).unwrap();
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Rejected));
    assert!(g.order_feedback.voice.is_none());
    assert_eq!(g.order_feedback.pulse.unwrap().pos, [2., 0.]);
    assert!(g.notice.contains("Rejected by host"));
    g.order_feedback.advance(1. / 60.);
    g.pending_orders.extend([
        PendingOrder {
            requested: 3,
            single: None,
            ..order(4)
        },
        order(5),
    ]);
    g.view.receipts =
        serde_json::from_str(r#"{"newest":5,"seen":31,"accepted":23,"groups":[[4,2]]}"#).unwrap();
    g.confirm_orders();
    assert!(g.notice.contains("2 of 3 units"), "{}", g.notice);
    assert!(g.order_feedback.voice.is_none());
    assert_eq!(g.order_feedback.pulse.unwrap().pos, [4., 0.]);
}

pub(super) struct PendingOrder {
    ticket: u64,
    label: &'static str,
    first_order: Option<u32>,
    sent: Instant,
    pub(super) deployment: bool,
    pub(super) destination: Option<Point>,
    queued: bool,
    single: Option<u32>,
    voice: Option<(usize, OrderVoice)>,
    requested: usize,
    dismount: Option<Dismount>,
}

// Capture the passenger IDs at order time. A later snapshot alone cannot
// distinguish an explicit unload from casualties or another player's cargo.
pub(super) struct Dismount {
    selected: Vec<u32>,
    owner: usize,
    passengers: Vec<(u32, u32)>,
}

impl Dismount {
    fn capture(g: &Game, order: &Order) -> Option<Self> {
        let (Order::Disembark(ids)
        | Order::Command {
            ids,
            action: Command::Unload,
            queue: true,
        }) = order
        else {
            return None;
        };
        Self::passengers(g, ids, false)
    }

    // Follow delayed Q when the actual drop becomes visible, not when
    // the host first accepts the route. Recheck the current selection.
    pub(super) fn queued(g: &Game) -> Option<Self> {
        if !g
            .controlled_selection()
            .any(|u| u.orders.contains(&Command::Unload))
        {
            return None;
        }
        Self::passengers(g, &g.selected, true)
    }

    fn passengers(g: &Game, ids: &[u32], queued: bool) -> Option<Self> {
        let owner = g.team();
        let passengers: Vec<_> = g
            .state()
            .units
            .iter()
            .filter_map(|u| {
                let carrier = u.mounted?;
                (u.owner == owner
                    && u.alive()
                    && ids.contains(&carrier)
                    && (!queued || g.unit(carrier)?.orders.contains(&Command::Unload)))
                .then_some((carrier, u.id))
            })
            .collect();
        (!passengers.is_empty()).then(|| Self {
            selected: ids.to_vec(),
            owner,
            passengers,
        })
    }

    pub(super) fn confirm(&self, selected: &mut Vec<u32>, units: &[Unit]) {
        if *selected != self.selected {
            return;
        }
        let present = |id| {
            units
                .iter()
                .any(|u| u.id == id && u.owner == self.owner && u.present())
        };
        // Replace in place to preserve group order and any unrelated units.
        for (index, &carrier) in self.selected.iter().enumerate().rev() {
            let mut landed = self
                .passengers
                .iter()
                .filter_map(|&(from, id)| (from == carrier && present(id)).then_some(id))
                .peekable();
            if landed.peek().is_some() && present(carrier) {
                selected.splice(index..=index, landed);
            }
        }
    }
}

fn acceptance(
    label: &str,
    queued: bool,
    single: Option<u32>,
    units: &[Unit],
    requested: usize,
    accepted: usize,
) -> String {
    if accepted < requested {
        return format!("{label}   ·   {accepted} of {requested} units");
    }
    let mut text = format!("{label}   ·   Accepted");
    // A mixed selection can have several different queue lengths. A guest
    // observes the most recent plan, even if a later ticket already changed it.
    if let Some(id) = single
        && let Some(u) = units.iter().find(|u| u.id == id)
    {
        if matches!(
            u.orders.as_slice(),
            [.., Command::Mount(_), Command::Fast(_)]
                | [.., Command::Mount(_), Command::Fast(_), Command::Face(_)]
        ) {
            return format!("Tow and deploy   ·   {} orders", u.orders.len());
        }
        if queued && u.orders.len() > 1 {
            text.push_str(&format!("   ·   {} orders", u.orders.len()));
        }
    }
    text
}

fn waypoint(command: Command) -> Option<Point> {
    match command {
        Command::Move(p)
        | Command::Fast(p)
        | Command::Reverse(p)
        | Command::AttackGround(p)
        | Command::FireAfterUnload(p)
        | Command::SmokeShell(p)
        | Command::SmokeGrenade(p)
        | Command::UnloadAt(p)
        | Command::Reposition(p) => Some(p),
        _ => None,
    }
}

fn order_label(order: &Order) -> Option<&'static str> {
    match order {
        Order::Command { action, queue, .. } => Some(match action {
            Command::Attack(_) | Command::AttackBuilding(_) if *queue => "Queued attack",
            Command::Move(_) | Command::Fast(_) | Command::Reverse(_) if *queue => {
                "Queued waypoint"
            }
            Command::Move(_) => "Move destination",
            Command::Fast(_) => "Fast destination",
            Command::Reverse(_) => "Reverse destination",
            Command::Attack(_) | Command::AttackBuilding(_) => "Attack target",
            Command::Garrison(_) if *queue => "Queued garrison",
            Command::Resupply(_) if *queue => "Queued resupply",
            Command::Resupply(_) => "Resupply",
            Command::Refill if *queue => "Queued refill and return",
            Command::Refill => "Refill and return",
            Command::Refilling { .. } => return None,
            Command::AutoRefill(true) => "Auto-refill on",
            Command::AutoRefill(false) => "Auto-refill off",
            Command::AutoSmoke(true) => "Auto smoke and reverse on",
            Command::AutoSmoke(false) => "Auto smoke and reverse off",
            Command::AutoEvade(true) => "Auto evade and flares on",
            Command::AutoEvade(false) => "Auto evade and flares off",
            Command::Mount(_) if *queue => "Queued boarding",
            Command::Garrison(_) => "Occupy building",
            Command::Mount(_) => "Board transport",
            Command::Pickup(_) => return None, // Only the host dispatches the transport.
            Command::Ungarrison => "Exit building",
            Command::Unload if *queue => "Queued unload / exit",
            Command::Unload => "Unload",
            Command::Stop => "Stop",
            Command::CounterBattery(true) => "Counter-battery on",
            Command::CounterBattery(false) => "Counter-battery off",
            Command::ReturnFire(true) => "Hold fire",
            Command::ReturnFire(false) => "Fire freely",
            Command::AttackGround(_) if *queue => "Queued ground fire",
            Command::AttackGround(_) => "Fire on ground",
            Command::FireAfterUnload(_) => return None,
            Command::SmokeShell(_) => "Smoke shell",
            Command::SmokeGrenade(_) => "Smoke grenade",
            Command::HullSmoke => "Hull smoke",
            Command::Flares => "Deploy flares",
            Command::UnloadAt(_) => "Fast move and unload",
            Command::Reposition(_) => "Reposition",
            Command::FaceDefense(_) => "Face defence",
            Command::Face(_) => "Face direction",
            Command::DigIn => "Dig in",
            Command::Sell => "Refund",
            Command::Evacuate => "Evacuate",
        }),
        Order::MoveFacing { movement, .. } => Some(match movement {
            Travel::Normal => "Move and face",
            Travel::Fast => "Fast move and face",
            Travel::Reverse => "Reverse and face",
        }),
        Order::Formation { queue: true, .. } => Some("Queued formation"),
        Order::Formation { .. } => Some("Formation"),
        Order::Disembark(_) => Some("Unload / exit"),
        Order::ToggleFire(_) => Some("Toggle hold fire"),
        Order::Buy { .. } | Order::Starter => Some("Deployment"),
        Order::BuyPlane(_) => Some("Airwing purchase"),
        Order::Relaunch { .. } | Order::LaunchPlanes { .. } => Some("Sortie"),
        Order::Reinforce(_) => Some("Reinforcements"),
        Order::Rail(_) | Order::RailTo { .. } => Some("Train booking"),
        Order::SendTrain => Some("Send train"),
        Order::RefundTrain => Some("Train refund"),
        _ => None,
    }
}
pub const CATEGORIES: [&str; 9] = ["All", "LOG", "INF", "TNK", "REC", "AA", "ART", "HEL", "AIR"];
pub const PAGE: usize = 8;

fn cycle(index: usize, delta: i32, n: usize) -> usize {
    (index as i32 + delta).rem_euclid(n.max(1) as i32) as usize
}

impl Mode {
    pub(crate) fn travel(self) -> Travel {
        match self {
            Mode::Fast => Travel::Fast,
            Mode::Reverse => Travel::Reverse,
            _ => Travel::Normal,
        }
    }
}

impl Game {
    #[cfg(any(test, feature = "playtest"))]
    pub(crate) fn launch_test_plane(&mut self) {
        let s = self.sim.as_mut().unwrap();
        let id = s.hangar.iter().find(|plane| plane.owner == 0).unwrap().id;
        assert!(s.apply(
            0,
            Order::Relaunch {
                id,
                pos: [0., 0.],
                gate: Some(1),
                movement: Travel::Fast
            }
        ));
        for _ in 0..isle_rules::DELIVERY_DELAY_TICKS {
            s.step();
        }
        self.airwing = false;
        self.sync();
    }

    /// A transport write only queues input. Show the receipt returned by the
    /// authoritative seat, including rejections when two snapshots coalesce.
    pub(super) fn order(&mut self, order: Order) -> bool {
        // A drawn line can already have lost an unreachable slot during
        // preview. Keep the original denominator even if selection changes.
        let movers = |ids: &[u32]| {
            ids.iter()
                .map(|&id| self.state().formation_mover(id, true).map_or(id, |u| u.id))
                .collect::<HashSet<_>>()
                .len()
        };
        let requested = match &order {
            Order::Command {
                ids,
                action: Command::Unload | Command::UnloadAt(_) | Command::AttackGround(_),
                queue: true,
            } => movers(ids),
            Order::Command { ids, .. } | Order::Disembark(ids) | Order::ToggleFire(ids) => {
                ids.len()
            }
            Order::Formation {
                slots, queue: true, ..
            } => movers(&self.selected).max(slots.len()),
            Order::Formation { slots, .. } => self.selected.len().max(slots.len()),
            _ => 1,
        };
        let dismount = Dismount::capture(self, &order);
        let voice = OrderVoice::capture(self, &order);
        let label = order_label(&order);
        let tactical = matches!(
            order,
            Order::Formation { .. }
                | Order::MoveFacing { .. }
                | Order::Command { .. }
                | Order::Disembark(_)
                | Order::ToggleFire(_)
        );
        let first_order = tactical.then_some(self.state().tick / HZ);
        let deployment = matches!(
            order,
            Order::Buy { .. } | Order::BuyPlane(_) | Order::Starter
        );
        let mut queued = false;
        let mut single = None;
        let destination = match &order {
            Order::MoveFacing {
                id, dest, queue, ..
            } => {
                queued = *queue;
                single = self.state().formation_mover(*id, *queue).map(|u| u.id);
                Some(*dest)
            }
            Order::Command { ids, action, queue } => {
                queued = *queue && action.queueable();
                if let [id] = ids.as_slice()
                    && (queued || waypoint(*action).is_some())
                {
                    single = if queued
                        && matches!(
                            action,
                            Command::Unload | Command::UnloadAt(_) | Command::AttackGround(_)
                        ) {
                        self.state().formation_mover(*id, true).map(|u| u.id)
                    } else {
                        Some(*id)
                    };
                }
                match action {
                    Command::Attack(id) | Command::Mount(id) | Command::Resupply(id) => {
                        self.unit(*id).map(|u| u.pos)
                    }
                    Command::AttackBuilding(id) | Command::Garrison(id) => {
                        self.state().building(*id).map(|s| s.pos)
                    }
                    _ => waypoint(*action),
                }
            }
            Order::Buy { pos, .. }
            | Order::Relaunch { pos, .. }
            | Order::LaunchPlanes { pos, .. } => Some(*pos),
            Order::Formation { slots, queue, .. } if !slots.is_empty() => {
                queued = *queue;
                // After flank assignment the list follows unit IDs. Pulse a
                // real destination near the centre, even on a bent line.
                let center =
                    slots.iter().map(|&(_, p)| Vec2::from(p)).sum::<Vec2>() / slots.len() as f32;
                let distance = |p: Point| Vec2::from(p).distance_squared(center);
                slots
                    .iter()
                    .map(|&(_, p)| p)
                    .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
            }
            Order::Reinforce(items) | Order::Rail(items) | Order::RailTo { batch: items, .. } => {
                items.last().map(|item| item.pos)
            }
            _ => None,
        };
        if let Some(session) = &self.session {
            if label.is_some() && self.pending_orders.len() >= 64 {
                self.order_feedback.reject(destination);
                return false;
            }
            let Some(ticket) = session.try_order(order) else {
                if label.is_some() {
                    self.order_feedback.reject(destination);
                }
                return false;
            };
            if let Some(label) = label {
                self.pending_orders.push(PendingOrder {
                    ticket,
                    label,
                    first_order,
                    sent: Instant::now(),
                    deployment,
                    destination,
                    queued,
                    single,
                    voice,
                    requested,
                    dismount,
                });
                self.message(&format!("{label}   ·   Pending"));
            }
            return true;
        }
        let Some(sim) = &mut self.sim else {
            return false;
        };
        let rematch = order == Order::Rematch;
        let accepted = sim.apply_count(0, order);
        if accepted == 0 {
            if label.is_some() {
                self.order_feedback.reject(destination);
            }
            return false;
        }
        if rematch {
            sim.apply(1, Order::Rematch);
            sim.bot(1);
            self.reset_round();
        }
        self.sync();
        if let Some(dismount) = dismount {
            dismount.confirm(&mut self.selected, &self.view.state.units);
        }
        if let Some(issued) = first_order {
            self.history.first_order.get_or_insert(issued);
        }
        if let Some(label) = label {
            // The rules can snap a move to nearby clear ground.
            let actual = single
                .and_then(|id| self.unit(id))
                .and_then(|u| u.orders.last())
                .and_then(|c| waypoint(*c));
            self.order_feedback.record_with_voice(
                if queued {
                    Response::Queued
                } else {
                    Response::Accepted
                },
                actual.or(destination),
                voice.filter(|_| accepted == requested),
            );
            if !deployment {
                self.message(&acceptance(
                    label,
                    queued,
                    single,
                    &self.state().units,
                    requested,
                    accepted,
                ));
                self.notice_time = 0.85;
            }
        }
        true
    }

    pub(super) fn confirm_orders(&mut self) {
        if self.pending_orders.is_empty() {
            return;
        }
        let receipts = &self.view.receipts;
        let units = &self.view.state.units;
        let mut notice = None;
        let mut failed = false;
        let mut partial = false;
        self.pending_orders.retain(|pending| {
            let elapsed = pending.sent.elapsed();
            let count = receipts.count(pending.ticket);
            if count.is_none() && elapsed < Duration::from_secs(3) {
                return true;
            }
            let label = pending.label;
            if let Some(accepted) = count.filter(|&n| n > 0) {
                if let Some(dismount) = &pending.dismount {
                    dismount.confirm(&mut self.selected, units);
                }
                if let Some(issued) = pending.first_order {
                    self.history.first_order.get_or_insert(issued);
                }
                // The pulse and text refer to the same ticket. A complete
                // success cannot hide a partial result in the same update.
                if !failed && (!partial || accepted < pending.requested) {
                    partial = accepted < pending.requested;
                    self.order_feedback.record_with_voice(
                        if pending.queued {
                            Response::Queued
                        } else {
                            Response::Accepted
                        },
                        pending.destination,
                        pending.voice.filter(|_| !partial),
                    );
                    let mut status = acceptance(
                        label,
                        pending.queued,
                        pending.single,
                        units,
                        pending.requested,
                        accepted,
                    );
                    if self.diagnostics.is_some() {
                        status.push_str(&format!("   {} ms", elapsed.as_millis()));
                    }
                    notice = Some(status);
                }
            } else {
                failed = true;
                let reason = if count.is_some() {
                    self.order_feedback.reject(pending.destination);
                    "Rejected by host"
                } else {
                    self.order_feedback
                        .record(Response::Unconfirmed, pending.destination);
                    "No confirmation"
                };
                notice = Some(format!("{label}   ·   {reason}"));
            }
            false
        });
        if let Some(text) = notice {
            self.message(&text);
            if !failed {
                self.notice_time = 0.95;
            }
        }
        if !self.can_order() {
            self.order_feedback = Default::default();
        }
    }

    pub(super) fn unit(&self, id: u32) -> Option<&Unit> {
        self.state().units.iter().find(|u| u.id == id && u.alive())
    }
    pub(super) fn card_indices(&self) -> impl Iterator<Item = usize> {
        self.deck()
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                self.category == 0 || catalog().units[c.unit].category == CATEGORIES[self.category]
            })
            .map(|(i, _)| i)
    }
    pub(super) fn cards(&self) -> Vec<usize> {
        self.card_indices().collect()
    }
    /// Manual selection supersedes auto-selection, never the order or its receipt.
    pub(super) fn manual_selection(&mut self) {
        self.inspected = None;
        self.selected_building = None;
        self.selecting = None;
        for pending in &mut self.pending_orders {
            pending.dismount = None;
        }
    }

    pub(super) fn select_at_id(&mut self, id: u32) {
        let Some(unit) = self.unit(id).filter(|u| u.present()) else {
            return;
        };
        let owned = unit.owner == self.team() && !unit.train();
        self.manual_selection();
        self.selected.clear();
        if owned {
            self.selected.push(id);
        } else {
            self.inspected = Some(id);
        }
    }

    pub(super) fn deploying(&self) -> bool {
        self.selecting.is_some() || self.pending_orders.iter().any(|p| p.deployment)
    }

    pub(super) fn clear_task(&mut self) {
        self.inspected = None;
        self.selected_building = None;
        self.clear_placement();
        self.reset_travel();
    }

    pub(super) fn clear_placement(&mut self) {
        self.cancel_pointer();
        self.buying = None;
        self.selected_planes.clear();
    }
    pub(super) fn available(&self, card: usize) -> u32 {
        self.state().remaining[self.team()]
            .get(card)
            .copied()
            .unwrap_or(0)
    }
    fn issue(&mut self, action: Command, queue: bool) {
        self.issue_selection(Order::Command {
            ids: self.selected.clone(),
            action,
            queue,
        });
    }

    pub(super) fn issue_selection(&mut self, order: Order) {
        let queue = matches!(
            order,
            Order::Command { queue: true, .. } | Order::MoveFacing { queue: true, .. }
        );
        if self.selected.is_empty() {
            self.order_feedback.reject(None);
            self.message("No unit selected.");
            return;
        }
        if !self.order(order) {
            if self.order_feedback.new != Some(Response::Rejected) {
                self.order_feedback.reject(None);
            }
            self.message(if queue && self.session.is_none() {
                "Cannot queue that order."
            } else {
                "No selected unit can take that order."
            });
        }
        self.finish_target(queue);
    }

    pub(super) fn building_target(&self, p: Point) -> Option<usize> {
        let s = self.state();
        let cursor = self.project(p);
        let first = s.map().site_count();
        let district = s.building_at(p);
        if let Some(id) = district
            && id >= first
        {
            return Some(id);
        }
        // A rooftop projects over the ground behind it. Use the same
        // camera ray for hover, selection, orders and the sight tool.
        let offset = Vec2::from_angle(-self.yaw).rotate(Vec2::Y) * 0.75;
        if let Some(id) = s
            .map()
            .structure_above(p, offset.into(), |i| !self.destroyed(i))
            .or_else(|| s.map().structure_at(p).filter(|&i| !self.destroyed(i)))
        {
            return Some(id);
        }
        // Keep an overview click close to the landmark forgiving. At street
        // scale only a roof should target a site.
        district
            .filter(|&i| {
                self.metres_per_pixel() > 4.
                    && self
                        .project(s.building(i).unwrap().pos)
                        .distance_squared(cursor)
                        < 64.
            })
            .or_else(|| {
                s.defenses
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !self.destroyed(first + i))
                    .map(|(i, d)| (first + i, self.project(d.pos).distance_squared(cursor)))
                    .filter(|(_, distance)| *distance < 121.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
            })
    }
    fn ground_error(&self, pos: Point) -> &'static str {
        if self.map().ground(pos) {
            "No space here."
        } else {
            "Open water."
        }
    }
    pub(super) fn target(&mut self, pos: Point, queue: bool, contact: Option<u32>) {
        if !self.can_order() {
            return;
        }
        if pos.iter().any(|p| p.abs() > self.map().size * 0.5) {
            self.order_feedback.reject(None);
            self.message("Outside the map.");
            return;
        }
        if !self.selected_planes.is_empty() {
            let order = Order::LaunchPlanes {
                ids: std::mem::take(&mut self.selected_planes),
                pos,
                gate: self.entry.gate(),
                movement: self.mode.travel(),
            };
            self.airwing = false;
            if !self.order(order) {
                self.message("Flight unavailable.");
            }
            self.finish_target(false);
            return;
        }
        if let Some(i) = self.buying {
            if self.available(i) == 0 {
                self.order_feedback.reject(Some(pos));
                self.message("Not enough stock for that order.");
                return;
            }
            let request = if self.state().phase == Phase::Lobby {
                if !self.state().deployable(self.team(), i, pos) {
                    self.order_feedback.reject(Some(pos));
                    self.message("Invalid deployment position.");
                    return;
                }
                self.selecting = Some(self.state().next_id);
                Order::Buy { card: i, pos }
            } else {
                let card = self.deck().cards[i];
                let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
                let pos = if mover.can_fly() {
                    pos
                } else {
                    let Some(ground) = self.map().nearby_ground(pos) else {
                        self.order_feedback.reject(Some(pos));
                        self.message(self.ground_error(pos));
                        return;
                    };
                    ground
                };
                let item = Reinforcement {
                    card: i,
                    pos,
                    gate: self.entry.gate(),
                    movement: self.mode.travel(),
                };
                if self
                    .state()
                    .rail_option_to(self.team(), item, self.entry.station())
                    .is_some_and(|r| self.choose_rail(&r))
                {
                    match self.entry.station() {
                        Some(station) => Order::RailTo {
                            station,
                            batch: vec![item],
                        },
                        None => Order::Rail(vec![item]),
                    }
                } else if self.entry.rail() && self.rail_card() {
                    self.order_feedback.reject(Some(pos));
                    let reason = self
                        .state()
                        .train_for(self.team())
                        .and_then(|t| t.station)
                        .and_then(|i| self.station_blocker(i))
                        .unwrap_or_else(|| "Train unavailable.".into());
                    self.message(&reason);
                    return;
                } else {
                    Order::Reinforce(vec![item])
                }
            };
            let booking = matches!(request, Order::Rail(_));
            if !self.order(request) {
                self.selecting = None;
                self.message("Cannot place that order.");
            } else if booking {
                // Keep repeat purchases on the same train. A full train must
                // never silently turn the next click into a road purchase.
                self.entry = Entry::Rail(None);
            }
            self.finish_target(queue);
            return;
        }
        self.issue_point(
            self.point_command_in_plan(pos, contact, queue || self.gestures.queue_fire),
            pos,
            queue,
        );
    }

    pub(super) fn issue_point(
        &mut self,
        intent: Result<Command, &'static str>,
        pos: Point,
        queue: bool,
    ) {
        match intent {
            Ok(order) => {
                let armed = self.mode == Mode::AttackGround
                    && std::mem::take(&mut self.gestures.queue_fire);
                self.issue(order, queue || armed);
                if armed && !queue
                    || matches!(order, Command::Resupply(_))
                        && !matches!(self.mode, Mode::Move | Mode::Fast | Mode::Reverse)
                {
                    self.reset_travel();
                }
            }
            Err(reason) => {
                self.order_feedback.reject(Some(pos));
                self.message(reason);
            }
        }
    }

    /// Resolve once for both the press preview and the eventual order.
    pub(super) fn point_command(
        &self,
        pos: Point,
        contact: Option<u32>,
    ) -> Result<Command, &'static str> {
        self.point_command_in_plan(pos, contact, self.fire_queued())
    }

    pub(super) fn reposition_command(&self, pos: Point) -> Result<Command, &'static str> {
        let command = Command::Reposition(pos);
        self.controlled_selection()
            .any(|u| self.state().may_order(u, command))
            .then_some(command)
            .ok_or("Choose clear ground inside your deployment area.")
    }

    // A queued supply stop can follow a salvo while Shift keeps the
    // targeting mode armed. Resolve it before treating the click as a shot.
    pub(super) fn supply_intent(
        &self,
        target: &Unit,
        queued: bool,
    ) -> Option<Result<Command, &'static str>> {
        if self.state().phase != Phase::Playing
            || target.team != self.team()
            || !self
                .controlled_selection()
                .any(|u| u.supply_pair(target).is_some())
        {
            return None;
        }
        let command = Command::Resupply(target.id);
        Some(
            self.controlled_selection()
                .any(|u| self.state().may_order_in_plan(u, command, queued))
                .then_some(command)
                .ok_or("Out of supply"),
        )
    }

    fn point_command_in_plan(
        &self,
        pos: Point,
        contact: Option<u32>,
        queued: bool,
    ) -> Result<Command, &'static str> {
        if pos.iter().any(|p| p.abs() > self.map().size * 0.5) {
            return Err("Outside the map.");
        }
        let clicked = contact.and_then(|id| self.unit(id));
        if (queued || matches!(self.mode, Mode::Move | Mode::Fast | Mode::Reverse))
            && let Some(intent) = clicked.and_then(|target| self.supply_intent(target, queued))
        {
            return intent;
        }
        if matches!(self.mode, Mode::AttackGround | Mode::SmokeShell) {
            let mut weapons = self.firing_weapons(queued).peekable();
            if weapons.peek().is_some()
                && weapons.all(|(_, origin, w)| {
                    Vec2::from(origin).distance(pos.into()) < w.minimum_range()
                })
            {
                return Err("Inside minimum range");
            }
        }
        match self.mode {
            Mode::AttackGround => {
                // Artillery always gets a point so it fires a finite volley.
                if !self
                    .controlled_selection()
                    .any(|u| u.is_battery() || self.state().unloading_shooter(u).is_some())
                    && let Some(site) = self.building_target(pos)
                {
                    return Ok(Command::AttackBuilding(site));
                }
                return Ok(Command::AttackGround(pos));
            }
            Mode::SmokeShell | Mode::SmokeGrenade => {
                let (action, reason) = if self.mode == Mode::SmokeGrenade {
                    static RANGE_ERROR: std::sync::LazyLock<String> =
                        std::sync::LazyLock::new(|| {
                            format!("Grenade out of range · {} m", isle_rules::GRENADE_RANGE)
                        });
                    (Command::SmokeGrenade(pos), RANGE_ERROR.as_str())
                } else {
                    (Command::SmokeShell(pos), "No loaded smoke gun in range")
                };
                return self
                    .controlled_selection()
                    .any(|u| self.state().may_order_in_plan(u, action, queued))
                    .then_some(action)
                    .ok_or(reason);
            }
            Mode::UnloadAt => return Ok(Command::UnloadAt(pos)),
            Mode::Reposition => return self.reposition_command(pos),
            _ => {}
        }
        let building = self.building_target(pos);
        let infantry = self
            .selected
            .iter()
            .filter_map(|&id| self.unit(id))
            .any(|u| u.can_enter_building());
        let order = if let Some(other) = clicked
            && other.team != self.team()
        {
            if self.mode == Mode::Fast
                && other.infantry_target()
                && other.building.is_none()
                && let Some(lead) = self.controlled_selection().next()
                && self
                    .controlled_selection()
                    .all(|u| catalog().units[u.kind].assault_bike())
            {
                let contact = Vec2::from(other.pos);
                let approach = contact - Vec2::from(lead.firing_position(queued));
                let dir = approach
                    .try_normalize()
                    .unwrap_or_else(|| Vec2::from_angle(lead.heading));
                let exit = [30., 20., 10.]
                    .map(|d| (contact + dir * d).into())
                    .into_iter()
                    .find(|&p| self.map().segment_open(other.pos, p))
                    .ok_or("No clear exit for a charge")?;
                return Ok(Command::Fast(exit));
            }
            Command::Attack(other.id)
        } else if let Some(other) = clicked
            && catalog().units[other.kind].capacity > 0
            && self.controlled_selection().any(Unit::can_board)
        {
            Command::Mount(other.id)
        } else if let Some(i) = building
            && let Some(enemy) = self
                .state()
                .units
                .iter()
                .find(|u| u.building == Some(i) && u.team != self.team())
        {
            Command::Attack(enemy.id)
        } else if let Some(i) = building
            && infantry
            && self.state().available_building(i, self.team())
        {
            Command::Garrison(i)
        } else {
            if self.map().nearby_ground(pos).is_none()
                && !self.selected.is_empty()
                && !self
                    .selected
                    .iter()
                    .filter_map(|id| self.unit(*id))
                    .any(|u| u.can_fly())
            {
                return Err(self.ground_error(pos));
            }
            match self.mode {
                Mode::Move => Command::Move(pos),
                Mode::Fast => Command::Fast(pos),
                Mode::Reverse => Command::Reverse(pos),
                _ => unreachable!(),
            }
        };
        Ok(order)
    }
    fn deploy_batch(&mut self, order: Order) {
        self.selecting = Some(self.state().next_id);
        if !self.order(order) {
            self.selecting = None;
            self.message("Check card stock and deployment credits.");
        }
    }
    pub(super) fn rail_card(&self) -> bool {
        self.state().phase == Phase::Playing
            && self
                .buying
                .is_some_and(|i| self.deck().cards[i].rail_eligible())
            && isle_rules::freight_line(self.state().map_id, self.team()).is_some()
    }

    pub(super) fn rail_preview(&self) -> Option<isle_rules::RailOption> {
        if !self.rail_card() {
            return None;
        }
        let cursor = self.cursor.filter(|&p| !hud::panel_at(self, p))?;
        let pos = self.map().nearby_ground(self.ground(cursor))?;
        self.state().rail_option_to(
            self.team(),
            Reinforcement {
                card: self.buying?,
                pos,
                gate: self.entry.gate(),
                movement: self.mode.travel(),
            },
            self.entry.station(),
        )
    }

    pub(super) fn choose_rail(&self, r: &isle_rules::RailOption) -> bool {
        self.entry.rail() || self.entry == Entry::Auto && r.arrival < r.road_arrival
    }

    pub(super) fn perform(&mut self, a: Action) {
        if matches!(a, Action::Category(_) | Action::Page(_)) {
            self.roster_open = true;
        }
        match a {
            Action::SwitchTeam => {
                if self.can_switch_team() {
                    if let Some(session) = &self.session {
                        session.switch_team();
                    } else {
                        self.setup_team ^= 1;
                    }
                }
            }
            Action::Launch(room) => self.launch(room),
            Action::Setup => {
                self.room = Room::Setup;
                self.primary_friend = false;
                if self.setup_team == 1 && self.team_size(0) < isle_rules::TEAM_LIMIT {
                    self.setup_team = 0;
                }
                self.deck_menu = None;
            }
            Action::PrimaryFriend => self.primary_friend = !self.primary_friend,
            Action::DeckMenu(i) => {
                self.deck_menu = Some(i);
                self.deck_page = if i == 0 {
                    self.armoury.selected
                } else {
                    self.opponent
                } / 10;
            }
            Action::DeckPick(i, id) => {
                if i == 0 {
                    self.armoury.selected = id;
                    if self.view.host_lobby
                        && let Some(session) = &self.session
                    {
                        session.order(Order::Deck(self.chosen().clone()));
                    }
                } else {
                    self.opponent = id;
                }
                self.deck_menu = None;
            }
            Action::DeckPage(d) => {
                if d == 0 {
                    self.deck_menu = None;
                } else {
                    self.deck_page =
                        cycle(self.deck_page, d, self.armoury.decks().len().div_ceil(10));
                }
            }
            Action::AddBot(team) => {
                if let Some(session) = &self.session {
                    let deck = self.cpu_deck(self.opponent).clone();
                    session.order(Order::AddCpu {
                        team,
                        deck,
                        difficulty: self.difficulty,
                    });
                }
            }
            Action::Editor => {
                self.armoury.open();
                self.editor_return = self.room;
                self.room = Room::Editor;
            }
            Action::Back => {
                self.room = if self.room == Room::Editor {
                    self.editor_return
                } else {
                    Room::Home
                };
                self.options = false;
            }
            Action::Board(i) => {
                self.board = i;
                if self.view.host_lobby
                    && let Some(session) = &self.session
                {
                    session.order(Order::Setup {
                        map: i,
                        difficulty: self.difficulty,
                    });
                }
            }
            Action::Deck(delta) if self.in_lobby() => {
                let id = cycle(self.armoury.selected, delta, self.armoury.decks().len());
                self.perform(Action::DeckPick(0, id));
            }
            Action::Deck(delta) => {
                if self.in_match()
                    && (!self.can_order()
                        || self.state().phase != Phase::Lobby
                        || self.state().units.iter().any(|u| u.owner == self.team()))
                {
                    self.message("Reset deployment to change decks.");
                    return;
                }
                self.armoury.selected =
                    cycle(self.armoury.selected, delta, self.armoury.decks().len());
                if self.in_match() {
                    self.clear_task();
                    self.category = 0;
                    self.page = 0;
                    self.order(Order::Deck(self.chosen().clone()));
                }
            }
            Action::Difficulty => {
                self.difficulty = (self.difficulty + 1) % isle_rules::DIFFICULTIES.len()
            }
            Action::OpenDeployment => {
                if let Some(session) = &self.session {
                    session.open_deployment();
                }
            }
            Action::ToggleCpu(team, index) => {
                let cpu = &mut self.extra[team][index];
                cpu.kind = if cpu.kind == SeatKind::Cpu {
                    SeatKind::Closed
                } else {
                    SeatKind::Cpu
                };
            }
            Action::ToggleFriend(team, index) => {
                let seat = &mut self.extra[team][index];
                seat.kind = if seat.kind == SeatKind::Friend {
                    SeatKind::Closed
                } else {
                    SeatKind::Friend
                };
            }
            Action::CpuDeck(team, index, d) => {
                let cpu = &mut self.extra[team][index];
                cpu.deck = cycle(cpu.deck, d, self.armoury.decks().len());
            }
            Action::CpuLevel(team, index) => {
                let cpu = &mut self.extra[team][index];
                cpu.difficulty = (cpu.difficulty + 1) % isle_rules::DIFFICULTIES.len();
            }
            Action::Menu => {
                self.order_feedback = Default::default();
                self.confirm = true;
                self.clear_task();
            }
            Action::Guide(page) => {
                self.order_feedback = Default::default();
                self.cancel_pointer();
                self.guide = page;
            }
            Action::Resume => {
                self.confirm = false;
                self.options = false;
            }
            Action::Leave => self.launch(Room::Home),
            Action::Forfeit => {
                self.confirm = false;
                self.order(Order::Forfeit);
            }
            Action::Keys(edit) if self.options => self.edit_keys(edit),
            Action::Settings => {
                self.key_editor = None;
                self.order_feedback = Default::default();
                self.options = !self.options;
                if !self.options {
                    self.settings.save();
                }
            }
            Action::Track(delta) => self.playlist.skip(delta),
            Action::Adjust(index, delta) => self.settings.adjust(index, delta),
            Action::Vote if self.view.connected && self.history.cursor.is_none() => {
                self.clear_task();
                if self.view.state.phase == Phase::Finished {
                    self.order(Order::Rematch);
                } else if self.state().phase == Phase::Lobby {
                    if self.order(Order::Ready) {
                        self.roster_open = false;
                    } else {
                        self.order_feedback.reject(None);
                        self.message("Could not confirm readiness.");
                    }
                }
            }
            Action::Inspect => {
                self.inspect();
            }
            Action::ResetView => {
                self.gestures.zoom = None;
                self.yaw = 0.;
                self.zoom = 1.;
                self.focus = Vec2::ZERO;
            }
            Action::Focus(p) => {
                self.zoom = self.zoom.max(self.zoom_for_width(7_111.));
                self.focus_point(p);
            }
            Action::Zoom(v) => {
                self.gestures.zoom = None;
                self.zoom = (self.zoom * v).clamp(1., self.max_zoom());
                self.clamp_focus();
            }
            Action::Speed => self.speed = if self.speed >= 8 { 1 } else { self.speed * 2 },
            Action::Pause if self.paused && self.history.at_end() => self.restart_replay(),
            Action::Pause => self.paused = !self.paused,
            Action::Replay if !self.history.frames.is_empty() => {
                self.clear_task();
                self.airwing = false;
                self.order_feedback = Default::default();
                self.notice_time = 0.;
                self.restart_replay();
                self.speed = 4;
                self.selected.clear();
            }
            Action::Scrub => {
                if let Some(p) = self.cursor {
                    self.scrub_replay(p.x);
                }
            }
            Action::Seek(seconds) => self.skip_replay(seconds),
            Action::NextFight | Action::NextKill | Action::NextFlag => self.next_replay_event(a),
            Action::EndReplay => {
                self.cancel_pointer();
                self.displayed.clear();
                // Start at the live edge if a guest reconnects during review.
                self.feedback.disconnect();
                self.history.active = None;
                self.history.cursor = None;
                self.paused = false;
                self.speed = 1;
            }
            Action::Airwing if self.airwing || self.can_order() => {
                self.clear_task();
                self.airwing = !self.airwing;
            }
            Action::TrackPlane(id) if self.airwing => {
                self.clear_task();
                self.airwing = false;
                if let Some(pos) = self.unit(id).map(|u| u.pos) {
                    self.perform(Action::Select(id));
                    self.perform(Action::Focus(pos));
                }
            }
            Action::RefundPlane(id) if self.airwing && self.orders_available() => {
                self.order(Order::RefundPlane(id));
            }
            Action::TogglePlane(id) if self.airwing && self.orders_available() => {
                let s = self.state();
                if let Some(i) = self.selected_planes.iter().position(|&p| p == id) {
                    self.selected_planes.remove(i);
                    if self.selected_planes.is_empty() {
                        self.reset_travel();
                    }
                } else if s.phase == Phase::Playing
                    && s.hangar
                        .iter()
                        .any(|a| a.owner == self.team() && a.id == id && a.ready <= s.tick)
                {
                    self.selected.clear();
                    if self.entry.rail() {
                        self.entry = Entry::Auto;
                    }
                    self.selected_planes.push(id);
                }
            }
            _ if !self.can_order() => {}
            Action::SelectType(kind) => {
                self.select_type(Some(kind));
            }
            Action::Select(id) if self.unit(id).is_some_and(Unit::present) => {
                self.clear_task();
                self.select_at_id(id);
            }
            Action::All => {
                self.manual_selection();
                self.clear_task();
                self.selected = self
                    .state()
                    .units
                    .iter()
                    .filter(|u| {
                        u.owner == self.team() && u.alive() && u.mounted.is_none() && !u.train()
                    })
                    .map(|u| u.id)
                    .collect();
            }
            Action::Clear => {
                self.manual_selection();
                self.clear_task();
                self.selected.clear();
            }
            Action::Roster => self.roster_open = !self.roster_open,
            Action::ToggleWeapons => self.weapons_folded = !self.weapons_folded,
            Action::Category(c) => {
                self.category = c;
                self.page = 0;
            }
            Action::Page(d) => self.page = cycle(self.page, d, self.cards().len().div_ceil(PAGE)),
            Action::Gate(gate) => {
                self.entry = gate.map_or(Entry::Auto, Entry::Gate);
            }
            Action::SendTrain | Action::RefundTrain if self.can_order() => {
                let order = if a == Action::SendTrain {
                    Order::SendTrain
                } else {
                    Order::RefundTrain
                };
                if !self.order(order) {
                    self.message("Check the train and station before trying again.");
                } else if self.entry.rail() {
                    self.clear_placement();
                    self.entry = Entry::Auto;
                    self.reset_travel();
                }
            }
            Action::Rail if self.rail_card() => {
                self.entry = Entry::Rail(None);
            }
            Action::Station(i) if self.can_order() && self.state().phase == Phase::Playing => {
                if let Some(reason) = self.station_blocker(i) {
                    self.message(&reason);
                    return;
                }
                if !self.placing() {
                    self.manual_selection();
                    self.selected.clear();
                    self.roster_open = true;
                    self.category = 0;
                    self.page = 0;
                } else if !self.rail_card() {
                    return;
                }
                self.entry = Entry::Rail(Some(i));
            }
            Action::Card(i) => {
                if self.buying == Some(i) {
                    self.clear_task();
                    return;
                }
                let card = self.deck().cards[i];
                let unit = &catalog().units[card.unit];
                if self.state().phase == Phase::Playing && unit.speed == 0. {
                    self.message("Place a supply base during deployment.");
                    return;
                }
                if self.available(i) == 0 {
                    self.order_feedback.reject(None);
                    self.message("No stock left for this card.");
                    return;
                }
                if unit.category == "AIR"
                    && self.state().air_slots(self.team()).count() >= isle_rules::AIRWING_LIMIT
                {
                    self.order_feedback.reject(None);
                    self.message(&format!(
                        "Airwing full. Maximum {} planes.",
                        isle_rules::AIRWING_LIMIT
                    ));
                    return;
                }
                if self.state().credits[self.team()] < card.cost() {
                    self.order_feedback.reject(None);
                    self.message("Insufficient funds.");
                    return;
                }
                self.clear_task();
                self.manual_selection();
                if unit.category == "AIR" {
                    if self.order(Order::BuyPlane(i)) {
                        self.airwing = true;
                    } else {
                        self.message("Could not buy that plane.");
                    }
                    return;
                }
                self.buying = Some(i);
                if self.entry.rail()
                    && (!self.rail_card()
                        || self
                            .state()
                            .train_for(self.team())
                            .is_some_and(|t| t.depart.is_some()))
                {
                    self.entry = Entry::Auto;
                }
                self.selected.clear();
                self.reset_travel();
            }
            Action::Starter
                if self.state().phase == Phase::Lobby
                    && !self.state().units.iter().any(|u| u.owner == self.team())
                    && !self.deploying() =>
            {
                self.clear_task();
                self.deploy_batch(Order::Starter);
                self.roster_open = false;
            }
            Action::Reset => {
                self.perform(Action::Clear);
                self.order(Order::ResetPlan);
            }
            Action::Mode(mode) if self.state().phase == Phase::Playing && self.placing() => {
                self.reset_travel();
                self.mode = mode
            }
            Action::Mode(mode) => self.choose_mode(mode),
            Action::Command(Command::Unload) => {
                self.issue_selection(Order::Disembark(self.selected.clone()))
            }
            Action::Command(Command::ReturnFire(_)) => {
                self.issue_selection(Order::ToggleFire(self.selected.clone()))
            }
            Action::Command(action @ Command::AutoEvade(_)) if self.airwing => {
                // Keep the ready flight selected for the destination click.
                self.order(Order::Command {
                    ids: self.selected_planes.clone(),
                    action,
                    queue: false,
                });
            }
            Action::Command(c) => self.issue(c, false),
            Action::Target(p) => self.target(p, false, None),
            _ => {}
        }
    }
}

#[test]
fn reinforcement_entry_selection_dispatches_the_previewed_train_or_gate() {
    let mut g = Game {
        board: 1,
        ..default()
    };
    g.launch(Room::Practice);
    let s = g.sim.as_mut().unwrap();
    s.phase = Phase::Playing;
    s.zones[0].owner = Some(0);
    s.zones[6].owner = Some(0);
    g.sync();
    let line = isle_rules::freight_line(1, 0).unwrap();
    let p = line.stops[1].exit;
    g.perform(Action::Card(0));
    assert!(g.rail_card());
    let ui = hud::layout(&g);
    assert!(ui.iter().any(|tile| tile.action == Some(Action::Rail)));
    g.target(p, true, None);
    assert_eq!(g.state().trains[0].station, Some(1));
    g.perform(Action::Gate(Some(2)));
    g.target(p, true, None);
    assert_eq!(g.state().deliveries[0].gate, 2);
    g.perform(Action::Rail);
    g.target(g.map().entries[0][0], false, None);
    assert_eq!(g.state().trains[0].cargo.len(), 2);
    assert_eq!(g.state().deliveries.len(), 1);
    let ui = hud::layout(&g);
    let send = ui
        .iter()
        .find(|tile| tile.action == Some(Action::SendTrain))
        .unwrap();
    assert!(hud::hit(&g, send.rect.center()) == Some(Action::SendTrain));
    assert!(g.state().trains[0].engine.is_none());
    g.perform(Action::SendTrain);
    assert!(
        !hud::layout(&g)
            .iter()
            .any(|tile| tile.action == Some(Action::SendTrain))
    );
    let engine = g.state().trains[0].engine.unwrap();
    g.perform(Action::All);
    assert!(!g.selected.contains(&engine));
    g.select_at_id(engine);
    assert_eq!(g.inspected, Some(engine));
}

#[test]
fn fast_click_carries_a_spur_past_infantry_while_normal_click_attacks() {
    let mut g = Game::default();
    g.view.state.phase = Phase::Playing;
    let p = g.map().entries[0][0];
    let target = [p[0] + 45., p[1]];
    assert!(g.map().segment_open(target, [target[0] + 30., p[1]]));
    for (team, name) in ["vanguard_spur", "sdf_militia"].iter().enumerate() {
        let kind = catalog().units.iter().position(|u| u.id == *name).unwrap();
        g.view.state.units.push(Unit {
            id: team as u32 + 1,
            owner: team,
            team,
            kind,
            pos: [p, target][team],
            hp: 6.,
            morale: 100.,
            ..Default::default()
        });
    }
    g.selected = vec![1];
    g.mode = Mode::Move;
    assert_eq!(g.point_command(target, Some(2)), Ok(Command::Attack(2)));
    g.mode = Mode::Fast;
    assert_eq!(
        g.point_command(target, Some(2)),
        Ok(Command::Fast([target[0] + 30., target[1]]))
    );
}
