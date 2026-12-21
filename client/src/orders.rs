#[cfg(test)]
mod reliability;

use super::*;
use order_feedback::Response;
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
        movement: Travel::Normal,
        slots
    }));
    assert_eq!(g.order_feedback.pulse.unwrap().pos, center);
}

#[test]
fn an_accepted_mixed_order_reports_how_many_units_could_act() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    g.perform(Action::All);
    let total = g.selected.len();
    let eligible = g.eligible_count(Action::Command(Command::Unload));
    assert!(eligible > 0 && eligible < total);
    g.perform(Action::Command(Command::Unload));
    assert!(
        g.notice.contains(&format!("{eligible} of {total}")),
        "{}",
        g.notice
    );
    assert_eq!(g.order_feedback.new, Some(Response::Accepted));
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
        requested: 1,
        dismount: None,
    });
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    assert!(g.order_feedback.pulse.is_none());
    g.pending_orders[0].sent -= Duration::from_secs(4);
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Unconfirmed));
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
        requested: 1,
        dismount: None,
    };
    g.pending_orders.push(order(1));
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    g.view.receipts = serde_json::from_str(r#"{"newest":1,"seen":1,"accepted":1}"#).unwrap();
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Accepted));
    g.order_feedback.advance(1. / 60.);
    g.confirm_orders();
    assert!(g.order_feedback.new.is_none());
    g.pending_orders.extend([order(2), order(3)]);
    g.view.receipts = serde_json::from_str(r#"{"newest":3,"seen":7,"accepted":5}"#).unwrap();
    g.confirm_orders();
    assert_eq!(g.order_feedback.new, Some(Response::Rejected));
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
    requested: usize,
    dismount: Option<Dismount>,
}

// Capture the passenger IDs at order time. A later snapshot alone cannot
// distinguish an explicit unload from casualties or another player's cargo.
struct Dismount {
    selected: Vec<u32>,
    owner: usize,
    passengers: Vec<(u32, u32)>,
}

impl Dismount {
    fn capture(g: &Game, order: &Order) -> Option<Self> {
        let Order::Disembark(ids) = order else {
            return None;
        };
        let owner = g.team();
        let passengers: Vec<_> = g
            .state()
            .units
            .iter()
            .filter_map(|u| {
                let carrier = u.mounted?;
                (u.owner == owner && u.alive() && ids.contains(&carrier)).then_some((carrier, u.id))
            })
            .collect();
        (!passengers.is_empty()).then(|| Self {
            selected: ids.clone(),
            owner,
            passengers,
        })
    }

    fn confirm(&self, selected: &mut Vec<u32>, units: &[Unit]) {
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
    if queued
        && let Some(id) = single
        && let Some(u) = units.iter().find(|u| u.id == id)
        && u.orders.len() > 1
    {
        text.push_str(&format!("   ·   {} orders", u.orders.len()));
    }
    text
}

fn waypoint(command: Command) -> Option<Point> {
    match command {
        Command::Move(p) | Command::Fast(p) | Command::Reverse(p) | Command::AttackMove(p) => {
            Some(p)
        }
        _ => None,
    }
}

fn order_label(order: &Order) -> Option<&'static str> {
    match order {
        Order::Command { action, queue, .. } => Some(match action {
            Command::Attack(_) | Command::AttackBuilding(_) if *queue => "Queued attack",
            Command::Move(_) | Command::Fast(_) | Command::Reverse(_) | Command::AttackMove(_)
                if *queue =>
            {
                "Queued waypoint"
            }
            Command::Move(_) => "Move destination",
            Command::Fast(_) => "Fast destination",
            Command::Reverse(_) => "Reverse destination",
            Command::AttackMove(_) => "Attack move destination",
            Command::Attack(_) | Command::AttackBuilding(_) => "Attack target",
            Command::Garrison(_) if *queue => "Queued garrison",
            Command::Mount(_) if *queue => "Queued boarding",
            Command::Garrison(_) => "Occupy building",
            Command::Mount(_) => "Board transport",
            Command::Pickup(_) => return None, // Only the host dispatches the transport.
            Command::Ungarrison => "Exit building",
            Command::Unload => "Unload",
            Command::Stop => "Stop",
            Command::ReturnFire(true) => "Return fire only",
            Command::ReturnFire(false) => "Fire freely",
            Command::DigIn => "Dig in",
            Command::Sell => "Refund",
            Command::Evacuate => "Evacuate",
        }),
        Order::Formation { .. } => Some("Formation"),
        Order::Disembark(_) => Some("Unload / exit"),
        Order::ToggleFire(_) => Some("Toggle fire policy"),
        Order::Buy { .. } | Order::Starter | Order::Group(_) => Some("Deployment"),
        Order::Relaunch { .. } => Some("Sortie"),
        Order::Reinforce(_) => Some("Reinforcements"),
        _ => None,
    }
}
pub const CATEGORIES: [&str; 9] = ["All", "LOG", "INF", "TNK", "REC", "AA", "ART", "HEL", "AIR"];
pub const PAGE: usize = 8;

fn cycle(index: usize, delta: i32, n: usize) -> usize {
    (index as i32 + delta).rem_euclid(n.max(1) as i32) as usize
}

impl Wave {
    fn reopen(&mut self) {
        self.submitted = None;
        self.confirmed = false;
        self.editing = true;
    }
}

impl Mode {
    pub(crate) fn travel(self) -> Travel {
        match self {
            Mode::Fast => Travel::Fast,
            Mode::Reverse => Travel::Reverse,
            Mode::Attack => Travel::Attack,
            _ => Travel::Normal,
        }
    }
}

impl Game {
    /// A transport write only queues input. Show the receipt returned by the
    /// authoritative seat, including rejections when two snapshots coalesce.
    pub(super) fn order(&mut self, order: Order) -> bool {
        // A drawn line can already have lost an unreachable slot during
        // preview. Keep the original denominator even if selection changes.
        let requested = match &order {
            Order::Command { ids, .. } | Order::Disembark(ids) | Order::ToggleFire(ids) => {
                ids.len()
            }
            Order::Formation { slots, .. } => self.selected.len().max(slots.len()),
            _ => 1,
        };
        let dismount = Dismount::capture(self, &order);
        let label = order_label(&order);
        let tactical = matches!(
            order,
            Order::Formation { .. }
                | Order::Command { .. }
                | Order::Disembark(_)
                | Order::ToggleFire(_)
        );
        let first_order = tactical.then_some(self.state().tick / HZ);
        let deployment = matches!(order, Order::Buy { .. } | Order::Starter | Order::Group(_));
        let mut queued = false;
        let mut single = None;
        let destination = match &order {
            Order::Command { ids, action, queue } => {
                queued = *queue && action.queueable();
                if let [id] = ids.as_slice()
                    && (queued || waypoint(*action).is_some())
                {
                    single = Some(*id);
                }
                match action {
                    Command::Attack(id) | Command::Mount(id) => self.unit(*id).map(|u| u.pos),
                    Command::AttackBuilding(id) | Command::Garrison(id) => {
                        self.state().building(*id).map(|s| s.pos)
                    }
                    _ => waypoint(*action),
                }
            }
            Order::Buy { pos: p, .. } | Order::Relaunch { pos: p, .. } => Some(*p),
            Order::Formation { slots, .. } if !slots.is_empty() => {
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
            Order::Reinforce(items) => items.last().map(|item| item.pos),
            _ => None,
        };
        if let Some(session) = &self.session {
            if label.is_some() && self.pending_orders.len() >= 64 {
                self.order_feedback.reject(destination);
                return false;
            }
            let sending_wave = self.wave.confirmed && matches!(order, Order::Reinforce(_));
            let Some(ticket) = session.try_order(order) else {
                if label.is_some() {
                    self.order_feedback.reject(destination);
                }
                return false;
            };
            if sending_wave {
                self.wave.submitted = Some(ticket);
            }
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
        self.stop_advance();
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
            self.order_feedback.record(
                if queued {
                    Response::Queued
                } else {
                    Response::Accepted
                },
                actual.or(destination),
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
            let wave = self.wave.submitted == Some(pending.ticket);
            if wave {
                if count.is_some_and(|n| n > 0) {
                    self.wave = Wave::default();
                } else {
                    self.wave.reopen();
                }
            }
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
                    self.order_feedback.record(
                        if pending.queued {
                            Response::Queued
                        } else {
                            Response::Accepted
                        },
                        pending.destination,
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
                notice = Some(match (wave, count) {
                    (true, None) => "No confirmation · Check arrivals before resending".into(),
                    (true, Some(0)) => "Wave rejected by host · Edit the saved plan".into(),
                    _ => format!("{label}   ·   {reason}"),
                });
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
        self.selecting = None;
        for pending in &mut self.pending_orders {
            pending.dismount = None;
        }
    }

    pub(super) fn select_at_id(&mut self, id: u32) {
        let Some(unit) = self.unit(id).filter(|u| u.present()) else {
            return;
        };
        let owned = unit.owner == self.team();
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
        self.clear_placement();
        self.reset_travel();
    }

    pub(super) fn clear_placement(&mut self) {
        self.cancel_pointer();
        self.buying = None;
        self.relaunch = None;
        self.pending_group.clear();
    }
    pub(super) fn wave_cost(&self) -> u32 {
        self.wave
            .items
            .iter()
            .filter_map(|x| self.deck().cards.get(x.card))
            .map(|c| c.cost())
            .sum()
    }

    fn airwing_fits(&self, cards: &[usize]) -> bool {
        let planes = cards
            .iter()
            .chain(self.wave.items.iter().map(|x| &x.card))
            .filter(|&&i| catalog().units[self.deck().cards[i].unit].category == "AIR")
            .count();
        self.state().air_slots(self.team()).count() + planes <= isle_rules::AIRWING_LIMIT
    }
    /// Number of remaining payouts needed and unspent credits on dispatch.
    pub(super) fn wave_budget(&self) -> Option<(u32, u32)> {
        use isle_rules::{INCOME, INCOME_TICKS};
        let s = self.state();
        let cost = self.wave_cost();
        let cash = s.credits[self.team()];
        let count = cost.saturating_sub(cash).div_ceil(INCOME);
        let remaining = ((s.regulation() - 1) / INCOME_TICKS).saturating_sub(s.tick / INCOME_TICKS);
        (count <= remaining && self.wave.items.len() <= 64)
            .then(|| (count, cash + count * INCOME - cost))
    }
    pub(super) fn available(&self, card: usize) -> u32 {
        self.state().remaining[self.team()]
            .get(card)
            .copied()
            .unwrap_or(0)
            .saturating_sub(self.wave.items.iter().filter(|x| x.card == card).count() as u32)
    }
    /// Stock may have changed while a draft or earlier purchase was in flight.
    pub(super) fn wave_shortage(&self) -> Option<usize> {
        let stock = &self.state().remaining[self.team()];
        let items = &self.wave.items;
        (0..items.len().min(64)).find(|&i| {
            let card = items[i].card;
            let available = stock.get(card).copied().unwrap_or(0) as usize;
            available <= i && items[..i].iter().filter(|x| x.card == card).count() >= available
        })
    }
    pub(super) fn flush_wave(&mut self) {
        if !self.wave.confirmed || self.wave.submitted.is_some() || !self.can_order() {
            return;
        }
        if let Some(index) = self.wave_shortage() {
            self.wave.reopen();
            self.wave.page = index / 4;
            self.message("Wave paused · Check stock in your draft");
        } else if self.wave_cost() <= self.state().credits[self.team()] {
            // The host accepts or rejects the entire batch. Keep the plan
            // until that outcome arrives and never retry it automatically.
            if !self.order(Order::Reinforce(self.wave.items.clone())) {
                self.wave.reopen();
                self.message("Wave rejected · Check stock and destinations");
            } else if self.wave.submitted.is_none() {
                self.wave = Wave::default();
            }
        }
    }
    fn issue(&mut self, action: Command, queue: bool) {
        self.issue_selection(Order::Command {
            ids: self.selected.clone(),
            action,
            queue,
        });
    }

    pub(super) fn issue_selection(&mut self, order: Order) {
        let queue = matches!(order, Order::Command { queue: true, .. });
        if self.selected.is_empty() {
            self.order_feedback.reject(None);
            self.message("Select a unit first.");
            return;
        }
        if !self.order(order) {
            if self.order_feedback.new != Some(Response::Rejected) {
                self.order_feedback.reject(None);
            }
            self.message(if queue && self.session.is_none() {
                "Cannot queue that order. Release Shift to replace the plan."
            } else {
                "No selected unit can take that order."
            });
        }
        self.finish_target(queue);
    }

    pub(super) fn building_target(&self, p: Point) -> Option<usize> {
        let s = self.state();
        let cursor = self.project(p);
        let first = s.map().buildings.len();
        let district = s.building_at(p);
        if let Some(id) = district
            && id >= first
        {
            return Some(id);
        }
        if let Some(id) = s.map().structure_at(p).filter(|&i| !self.destroyed(i)) {
            return Some(id);
        }
        // Keep an overview click close to the landmark forgiving. At street
        // scale only a roof or an explicit occupy order should target a site.
        district
            .filter(|&i| {
                self.mode == Mode::Garrison
                    || (self.metres_per_pixel() > 4.
                        && self
                            .project(s.map().buildings[i].pos)
                            .distance_squared(cursor)
                            < 64.)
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
            "No space here. Choose clear ground."
        } else {
            "Open water. Choose a bank or a crossing."
        }
    }
    pub(super) fn target(&mut self, pos: Point, queue: bool, contact: Option<u32>) {
        if !self.can_order() {
            return;
        }
        if pos.iter().any(|p| p.abs() > self.map().size * 0.5) {
            self.order_feedback.reject(None);
            self.message("Outside the map. Stay inside the brass line.");
            return;
        }
        if let Some(id) = self.relaunch {
            let order = Order::Relaunch {
                id,
                pos,
                gate: self.gate,
                movement: self.mode.travel(),
            };
            if !self.order(order) {
                self.message("Plane unavailable. Check your Airwing.");
            }
            self.finish_target(false);
            return;
        }
        if self.buying.is_some() || !self.pending_group.is_empty() {
            let cards = self
                .buying
                .map_or_else(|| self.pending_group.clone(), |card| vec![card]);
            if !self.airwing_fits(&cards) {
                self.order_feedback.reject(Some(pos));
                self.message("Airwing full. Nine planes maximum.");
                return;
            }
            let deploy = self.state().phase == Phase::Lobby;
            let mut items: Vec<Reinforcement> = Vec::new();
            for &i in &cards {
                if self.available(i) <= items.iter().filter(|x| x.card == i).count() as u32 {
                    self.order_feedback.reject(Some(pos));
                    self.message("Not enough stock for that order.");
                    return;
                }
                if deploy && !self.state().deployable(self.team(), i, pos) {
                    self.order_feedback.reject(Some(pos));
                    self.message("Deploy on clear ground behind your line.");
                    return;
                }
                let card = self.deck().cards[i];
                let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
                let pos = if !deploy && !mover.can_fly() {
                    let Some(ground) = self.map().nearby_ground(pos) else {
                        self.order_feedback.reject(Some(pos));
                        self.message(self.ground_error(pos));
                        return;
                    };
                    ground
                } else {
                    pos
                };
                let movement = self.mode.travel();
                items.push(Reinforcement {
                    card: i,
                    pos,
                    gate: self.gate,
                    movement,
                });
            }
            if self.wave.editing {
                self.wave.items.extend(items);
                self.wave.page = (self.wave.items.len() - 1) / 4;
            } else {
                if deploy {
                    self.selecting = Some(self.state().next_id);
                }
                let request = if deploy {
                    Order::Buy {
                        card: items[0].card,
                        pos,
                    }
                } else {
                    Order::Reinforce(items)
                };
                if !self.order(request) {
                    self.selecting = None;
                    self.message("Cannot place that order. Check your credits.");
                }
            }
            self.finish_target(queue);
            return;
        }
        self.issue_point(self.point_command(pos, contact), pos, queue);
    }

    pub(super) fn issue_point(
        &mut self,
        intent: Result<Command, &'static str>,
        pos: Point,
        queue: bool,
    ) {
        match intent {
            Ok(order) => self.issue(order, queue),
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
        if pos.iter().any(|p| p.abs() > self.map().size * 0.5) {
            return Err("Outside the map. Stay inside the brass line.");
        }
        let clicked = contact.and_then(|id| self.unit(id));
        let building = self.building_target(pos);
        let infantry = self
            .selected
            .iter()
            .filter_map(|&id| self.unit(id))
            .any(|u| u.can_enter_building());
        let order = if let Some(other) = clicked
            && other.team != self.team()
        {
            Command::Attack(other.id)
        } else if let Some(other) = clicked
            && catalog().units[other.kind].capacity > 0
            && infantry
        {
            Command::Mount(other.id)
        } else if let Some(i) = building
            && self.mode == Mode::Attack
            && self.state().phase == Phase::Playing
        {
            Command::AttackBuilding(i)
        } else if let Some(i) = building
            && let Some(enemy) = self
                .state()
                .units
                .iter()
                .find(|u| u.building == Some(i) && u.team != self.team())
        {
            Command::Attack(enemy.id)
        } else if let Some(i) = building
            && (self.mode == Mode::Garrison
                || infantry && self.state().available_building(i, self.team()))
        {
            Command::Garrison(i)
        } else {
            if self.mode != Mode::Garrison
                && self.map().nearby_ground(pos).is_none()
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
                Mode::Attack => Command::AttackMove(pos),
                Mode::Garrison => return Err("Choose a building to occupy."),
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
    pub(super) fn perform(&mut self, a: Action) {
        if self.wave.submitted.is_some()
            && matches!(
                a,
                Action::Plan
                    | Action::Card(_)
                    | Action::Group(_)
                    | Action::ConfirmWave
                    | Action::Undo
                    | Action::DropOrder(_)
                    | Action::ClearWave
            )
        {
            self.message("Waiting for wave confirmation");
            return;
        }
        if matches!(
            a,
            Action::Menu
                | Action::Pause
                | Action::Guide(_)
                | Action::Plan
                | Action::Airwing
                | Action::Settings
                | Action::Card(_)
                | Action::Group(_)
        ) {
            self.stop_advance();
        }
        if matches!(a, Action::Category(_) | Action::Page(_)) {
            self.roster_open = true;
        }
        match a {
            Action::Launch(room) => self.launch(room),
            Action::Setup => self.room = Room::Setup,
            Action::Editor => {
                self.armoury.open();
                self.room = Room::Editor;
            }
            Action::Back => {
                self.room = Room::Home;
                self.options = false;
            }
            Action::Board(i) => self.board = i,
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
                if self.chosen().division == self.cpu_deck(self.opponent).division {
                    self.opponent = self.chosen().opponent();
                }
            }
            Action::Opponent(delta) => {
                self.opponent = cycle(self.opponent, delta, self.armoury.decks().len())
            }
            Action::Difficulty => self.difficulty = (self.difficulty + 1) % 3,
            Action::Teams => self.teams = !self.teams,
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
                cpu.difficulty = (cpu.difficulty + 1) % 3;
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
            Action::Settings => {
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
                    if !self.state().units.iter().any(|u| u.owner == self.team()) {
                        self.perform(Action::Starter);
                    }
                    if self.order(Order::Ready) {
                        self.roster_open = false;
                    } else {
                        self.order_feedback.reject(None);
                        self.message("Complete deployment before starting.");
                    }
                }
            }
            Action::Inspect => self.inspect(),
            Action::ResetView => {
                self.gestures.zoom = None;
                self.zoom = 1.;
                self.focus = Vec2::ZERO;
            }
            Action::Focus(p) => {
                self.zoom = self.zoom.max(self.zoom_for_width(16_000.));
                self.focus_point(p);
            }
            Action::Zoom(v) => {
                self.gestures.zoom = None;
                self.zoom = (self.zoom * v).clamp(1., self.max_zoom());
                self.clamp_focus();
            }
            Action::Advance => self.toggle_advance(),
            Action::Speed if self.advancing => self.stop_advance(),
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
                self.airwing = false;
                if let Some(pos) = self.unit(id).map(|u| u.pos) {
                    self.perform(Action::Select(id));
                    self.perform(Action::Focus(pos));
                }
            }
            Action::Relaunch(id) if self.airwing => {
                self.airwing = false;
                let s = self.state();
                if self.can_order()
                    && s.hangar
                        .iter()
                        .any(|a| a.owner == self.team() && a.id == id && a.ready <= s.tick)
                {
                    self.selected.clear();
                    self.relaunch = Some(id);
                    self.mode = Mode::Attack;
                }
            }
            _ if !self.can_order() => {}
            Action::DismissGuidance => self.guidance_dismissed = true,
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
                    .filter(|u| u.owner == self.team() && u.alive() && u.mounted.is_none())
                    .map(|u| u.id)
                    .collect();
            }
            Action::Clear => {
                self.manual_selection();
                self.clear_task();
                self.selected.clear();
            }
            Action::Roster => self.roster_open = !self.roster_open,
            Action::Category(c) => {
                self.category = c;
                self.page = 0;
            }
            Action::Page(d) => self.page = cycle(self.page, d, self.cards().len().div_ceil(PAGE)),
            Action::Card(i) => {
                if self.buying == Some(i) {
                    self.clear_task();
                    return;
                }
                if self.wave.confirmed {
                    self.order_feedback.reject(None);
                    self.message("Edit or clear your confirmed wave first.");
                    return;
                }
                if self.available(i) == 0 {
                    self.order_feedback.reject(None);
                    self.message("No stock left for this card.");
                    return;
                }
                if !self.airwing_fits(&[i]) {
                    self.order_feedback.reject(None);
                    self.message("Airwing full. Nine planes maximum, including planned purchases.");
                    return;
                }
                if self.state().credits[self.team()] < self.deck().cards[i].cost()
                    && !self.wave.editing
                {
                    self.order_feedback.reject(None);
                    self.message("Waiting for funds. Use Plan wave to reserve.");
                    return;
                }
                self.clear_task();
                self.manual_selection();
                self.buying = Some(i);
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
            Action::Group(i) => {
                self.clear_task();
                if self.state().phase == Phase::Lobby {
                    self.deploy_batch(Order::Group(i));
                } else if !self.wave.confirmed {
                    self.manual_selection();
                    self.selected.clear();
                    self.pending_group = self.deck().groups[i].cards.clone();
                    self.reset_travel();
                }
            }
            Action::Reset => {
                self.perform(Action::Clear);
                self.order(Order::ResetPlan);
            }
            Action::Plan => {
                self.clear_task();
                self.wave.editing = !self.wave.editing;
                self.roster_open = self.wave.editing;
                self.wave.confirmed = false;
            }
            Action::ConfirmWave
                if !self.wave.items.is_empty()
                    && self.wave_budget().is_some()
                    && self.wave_shortage().is_none() =>
            {
                self.clear_task();
                self.wave.editing = false;
                self.roster_open = false;
                self.wave.confirmed = true;
                self.flush_wave();
            }
            Action::Gate(id) => self.gate = id,
            Action::WavePage(dir) => {
                self.wave.page = cycle(self.wave.page, dir, self.wave.items.len().div_ceil(4))
            }
            Action::Undo if !self.wave.items.is_empty() => {
                self.perform(Action::DropOrder(self.wave.items.len() - 1))
            }
            Action::DropOrder(i) if i < self.wave.items.len() => {
                self.wave.items.remove(i);
                self.wave.page = self
                    .wave
                    .page
                    .min(self.wave.items.len().saturating_sub(1) / 4);
                self.wave.confirmed = false;
                self.wave.editing = true;
            }
            Action::ClearWave => {
                self.wave = Wave::default();
                self.roster_open = false;
                self.clear_task();
            }
            Action::Mode(mode)
                if self.state().phase == Phase::Playing
                    && self.placing()
                    && mode != Mode::Garrison =>
            {
                self.reset_travel();
                self.mode = mode
            }
            Action::Mode(mode) => {
                self.clear_task();
                self.mode = mode;
            }
            Action::Command(Command::Unload) => {
                self.issue_selection(Order::Disembark(self.selected.clone()))
            }
            Action::Command(c) => self.issue(c, false),
            Action::Target(p) => self.target(p, false, None),
            _ => {}
        }
    }
}
