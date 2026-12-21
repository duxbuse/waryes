//! The fixed tick driver is the only owner of battle time. Both local and
//! remote orders go through the same seat, funds, phase and visibility checks.
use super::*;
use catalog::{UnitType, catalog};
use std::f32::consts::PI;
use std::sync::Arc;

pub(crate) mod bot;
mod clock;
mod combat;
mod deploy;
mod estimate;
pub(crate) mod feedback;
mod movement;
mod sites;
mod sorties;
#[cfg(test)]
mod tests;

const STEP: f32 = 1.0 / HZ as f32;

fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn inside(p: Point, center: Point, size: Point) -> bool {
    (p[0] - center[0]).abs() <= size[0] * 0.5 && (p[1] - center[1]).abs() <= size[1] * 0.5
}
fn sign(team: usize) -> f32 {
    if team == 0 { -1. } else { 1. }
}

// Mulberry32 with deterministic wrapping arithmetic.
fn draw(state: &mut u32) -> f32 {
    *state = state.wrapping_add(0x6d2b79f5);
    let mut t = *state;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    ((t ^ (t >> 14)) as f64 / 4294967296.) as f32
}

impl Unit {
    pub fn alive(&self) -> bool {
        self.hp > 0.
    }
    fn data(&self) -> &'static UnitType {
        &catalog().units[self.kind]
    }
    pub fn present(&self) -> bool {
        self.alive() && self.mounted.is_none()
    }
    pub fn can_fly(&self) -> bool {
        self.data().can_fly()
    }
    pub fn landed(&self) -> bool {
        self.landing_ticks == LANDING_TICKS
    }
    pub fn airborne(&self) -> bool {
        self.can_fly() && !self.landed()
    }
    pub fn plane(&self) -> bool {
        self.data().category == "AIR"
    }
    fn on_foot(&self) -> bool {
        self.data().can_be_transported && self.data().capacity == 0
    }
}

impl Default for State {
    fn default() -> Self {
        let decks = &catalog().starters;
        Self::fresh(1, 0, 1, [decks[0].clone(), decks[decks.len() / 2].clone()])
    }
}

impl State {
    fn fresh(round: u32, map_id: usize, difficulty: usize, decks: [Deck; 2]) -> Self {
        let map = maps::get(map_id);
        let remaining = decks
            .each_ref()
            .map(|d| d.cards.iter().map(|c| c.quantity).collect());
        let buildings = map
            .buildings
            .iter()
            .map(|b| sites::authored_integrity(b.size, map.size))
            .collect();
        Self {
            round,
            view_team: None,
            phase: Phase::Lobby,
            tick: 0,
            ready: [false; 2],
            scores: [0; 2],
            credits: [START_CREDITS; 2],
            kills: [0; 2],
            map_id,
            difficulty,
            decks,
            remaining,
            units: Vec::new(),
            combat: Vec::new(),
            combat_history: None,
            zones: vec![Control::default(); map.zones.len()],
            buildings,
            defenses: Vec::new(),
            overtime: false,
            winner: None,
            deliveries: Vec::new(),
            hangar: Vec::new(),
            cpu: Vec::new(),
            relay: None,
            next_id: 1,
            rng: map_id as u32 + 1,
            bot_memory: BotMemory::default(),
        }
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.units.binary_search_by_key(&id, |u| u.id).ok()
    }

    // Owner 0 and 1 are the two primary commanders. Additional commanders
    // share objectives and sight with their side, never orders or purchases.
    fn side(&self, owner: usize) -> usize {
        if owner < 2 {
            owner
        } else {
            self.cpu[owner - 2].team
        }
    }

    fn account(&self, owner: usize) -> (&Deck, u32, &[u32]) {
        if owner < 2 {
            (
                &self.decks[owner],
                self.credits[owner],
                &self.remaining[owner],
            )
        } else {
            let cpu = &self.cpu[owner - 2];
            (&cpu.deck, cpu.credits, &cpu.remaining)
        }
    }

    pub fn add_cpu(&mut self, team: usize, deck: Deck, difficulty: usize) -> bool {
        self.add_commander(team, deck, difficulty, false)
    }

    pub fn add_guest(&mut self, team: usize, deck: Deck) -> bool {
        self.add_commander(team, deck, 0, true)
    }

    pub fn human_seats(&self) -> Vec<usize> {
        (0..2)
            .chain(
                self.cpu
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.human)
                    .map(|(i, _)| i + 2),
            )
            .collect()
    }

    fn votes_empty(&self) -> bool {
        self.ready == [false; 2] && !self.cpu.iter().any(|c| c.ready)
    }

    fn vote(&mut self, seat: usize) -> bool {
        if seat < 2 {
            self.ready[seat] = true;
        } else {
            self.cpu[seat - 2].ready = true;
        }
        self.ready == [true; 2] && self.cpu.iter().all(|c| !c.human || c.ready)
    }

    fn clear_votes(&mut self) {
        self.ready = [false; 2];
        for c in &mut self.cpu {
            c.ready = false;
        }
    }

    fn add_commander(&mut self, team: usize, deck: Deck, difficulty: usize, human: bool) -> bool {
        if self.phase != Phase::Lobby
            || !self.votes_empty()
            || self.view_team.is_some()
            || team > 1
            || difficulty > 2
            || self.cpu.iter().filter(|c| c.team == team).count() >= 4
            || deck.validate().is_err()
        {
            return false;
        }
        let remaining = deck.cards.iter().map(|c| c.quantity).collect();
        self.cpu.push(Cpu {
            team,
            human,
            ready: false,
            deck,
            difficulty,
            credits: START_CREDITS,
            remaining,
        });
        if !human && !self.bot_opening(self.cpu.len() + 1) {
            self.cpu.pop();
            return false;
        }
        true
    }

    fn reset_battle(&mut self, map: usize, difficulty: usize, rematch: bool) {
        let mut decks = self.decks.clone();
        if rematch {
            decks.swap(0, 1);
        }
        let mut next = Self::fresh(self.round + u32::from(rematch), map, difficulty, decks);
        if self.combat_history.is_some() {
            next.enable_combat_feedback();
        }
        // Preserve the index used for each authenticated connection.
        for mut c in self.cpu.drain(..) {
            c.team ^= usize::from(rematch);
            c.credits = START_CREDITS;
            c.ready = false;
            c.remaining = c.deck.cards.iter().map(|card| card.quantity).collect();
            let automated = !c.human;
            next.cpu.push(c);
            if automated {
                next.bot_opening(next.cpu.len() + 1);
            }
        }
        *self = next;
    }

    pub fn apply(&mut self, seat: usize, order: Order) -> bool {
        self.apply_count(seat, order) > 0
    }

    /// Number of units accepting a tactical order, or 1 for other accepted
    /// requests. Zero means rejection. Count at dispatch, before a later
    /// order or a simulation tick can change a unit's plan.
    pub fn apply_count(&mut self, seat: usize, order: Order) -> usize {
        let ready = if seat < 2 {
            self.ready[seat]
        } else if let Some(c) = self.cpu.get(seat - 2).filter(|c| c.human) {
            c.ready
        } else {
            return 0;
        };
        if self.view_team.is_some() || self.phase != Phase::Playing && ready {
            return 0;
        }
        let team = self.team(seat);
        let owner = if seat < 2 { team } else { seat };
        match (self.phase, order) {
            (Phase::Playing, Order::Forfeit) => {
                self.phase = Phase::Finished;
                self.winner = Some(1 - team);
                self.clear_votes();
            }
            (Phase::Lobby, Order::Setup { map, difficulty })
                if seat == 0 && map < maps::COUNT && difficulty <= 2 && self.votes_empty() =>
            {
                self.reset_battle(map, difficulty, false);
            }
            (Phase::Lobby, Order::Deck(deck)) if deck.validate().is_ok() => {
                if owner < 2 {
                    self.decks[owner] = deck;
                } else {
                    self.cpu[owner - 2].deck = deck;
                }
                self.reset_deployment(owner);
            }
            (Phase::Lobby, Order::ResetPlan) => self.reset_deployment(owner),
            (Phase::Lobby, Order::Starter) => return usize::from(self.deploy_group(owner, None)),
            (Phase::Lobby, Order::Group(i)) => {
                return usize::from(self.deploy_group(owner, Some(i)));
            }
            (Phase::Lobby | Phase::Playing, Order::Buy { card, pos }) => {
                return usize::from(self.purchase(owner, &[(card, pos)]));
            }
            (Phase::Playing, Order::Reinforce(wave)) => {
                return usize::from(self.reinforce(owner, &wave));
            }
            (
                Phase::Playing,
                Order::Relaunch {
                    id,
                    pos,
                    gate,
                    movement,
                },
            ) => return usize::from(self.relaunch(owner, id, pos, gate, movement)),
            (Phase::Playing, Order::Wave(wave)) => return usize::from(self.purchase(owner, &wave)),
            (Phase::Lobby | Phase::Playing, Order::Command { ids, action, queue }) => {
                return self.command_count(owner, &ids, action, queue);
            }
            (Phase::Playing, Order::Disembark(ids)) => {
                return self.split_command_count(
                    owner,
                    &ids,
                    |u| u.building.is_some(),
                    Action::Ungarrison,
                    Action::Unload,
                );
            }
            (Phase::Lobby | Phase::Playing, Order::ToggleFire(ids)) => {
                return self.split_command_count(
                    owner,
                    &ids,
                    |u| u.return_fire,
                    Action::ReturnFire(false),
                    Action::ReturnFire(true),
                );
            }
            (Phase::Lobby | Phase::Playing, Order::Formation { movement, slots }) => {
                return self.drawn_formation_count(owner, movement, &slots);
            }
            (Phase::Lobby, Order::Ready) => {
                if self.vote(seat) {
                    self.phase = Phase::Playing;
                }
            }
            (Phase::Finished, Order::Rematch) => {
                if self.vote(seat) {
                    self.reset_battle(self.map_id, self.difficulty, true);
                }
            }
            _ => return 0,
        }
        1
    }

    pub fn step(&mut self) {
        if self.phase != Phase::Playing {
            return;
        }
        for i in 0..self.cpu.len() {
            if !self.cpu[i].human {
                self.think(i + 2, self.cpu[i].difficulty);
            }
        }
        self.tick += 1;
        if let Some(history) = &mut self.combat_history {
            for stream in Arc::make_mut(history) {
                stream.expire(self.tick);
            }
        }
        self.advance_units();
        self.score();
        self.deliver();
    }

    /// Gameplay must not reveal hidden units, their cargo, planned moves,
    /// unreleased purchases or the host's random stream to the remote client.
    pub fn for_seat(&self, seat: usize) -> Self {
        if seat >= 2 && !self.cpu.get(seat - 2).is_some_and(|c| c.human) {
            return Self::default();
        }
        let team = self.team(seat);
        let mut view = self.clone();
        if let Some(history) = view.combat_history.take() {
            // Cloning the host state shares history. Copy only this team's cues.
            view.combat.clone_from(&history[team].events);
        }
        if seat >= 2 {
            // Present the guest's own account in the ordinary primary slot.
            // Keep every unit ID stable, changing only presentation ownership.
            let primary = usize::from(self.team(0) != team);
            let extra = &mut view.cpu[seat - 2];
            view.view_team = Some(team);
            view.ready = [self.ready[1 - primary], extra.ready];
            extra.ready = self.ready[primary];
            std::mem::swap(&mut extra.deck, &mut view.decks[team]);
            std::mem::swap(&mut extra.credits, &mut view.credits[team]);
            std::mem::swap(&mut extra.remaining, &mut view.remaining[team]);
            let normalize = |owner: usize| {
                if owner == seat {
                    team
                } else if owner == team {
                    seat
                } else {
                    owner
                }
            };
            for u in &mut view.units {
                u.owner = normalize(u.owner);
            }
            for report in &mut view.combat {
                if let Some(source) = &mut report.source {
                    source.unit.owner = normalize(source.unit.owner);
                }
                if let Some(target) = report
                    .impact
                    .as_mut()
                    .and_then(|strike| strike.unit.as_mut())
                {
                    target.owner = normalize(target.owner);
                }
            }
            for plane in &mut view.hangar {
                plane.owner = normalize(plane.owner);
            }
            for d in &mut view.deliveries {
                d.owner = normalize(d.owner);
            }
        }
        view.decks[1 - team] = catalog().starters[0].clone();
        view.remaining[1 - team].clear();
        view.credits[1 - team] = 0;
        view.deliveries.retain(|d| d.owner == team);
        view.hangar.retain(|plane| plane.owner == team);
        for cpu in &mut view.cpu {
            cpu.remaining.clear();
            cpu.credits = 0;
            if cpu.team != team {
                cpu.deck = catalog().starters[0].clone();
            }
        }
        view.rng = 0;
        view.bot_memory = BotMemory::default();
        view.units
            .retain(|u| u.team == team || (self.phase != Phase::Lobby && self.visible(u)));
        let visible: Vec<_> = view.units.iter().map(|u| u.id).collect();
        for u in &mut view.units {
            u.movement_residual = [0.; 2];
            // A newly spotted gun must not disclose shots from before contact.
            u.shot = None;
            u.plane_launch = None;
            u.retaliate = None;
            u.scan = 0;
            if u.team != team || u.owner != team {
                u.air_slot = None;
                u.timers.clear();
                u.target = None;
                u.aim = 0;
            } else if u
                .target
                .is_some_and(|id| visible.binary_search(&id).is_err())
            {
                // A contact may have moved out of sight later in this tick.
                u.target = None;
                u.aim = 0;
            }
            if u.team != team {
                u.orders.clear();
                u.path.clear();
                u.card = 0;
                u.ammo.clear();
                u.return_fire = false;
                u.returning = false;
                u.supply = 0;
                u.elapsed = 0;
            } else {
                let hidden = |order: &Action| matches!(order,Action::Attack(id) if visible.binary_search(id).is_err());
                if u.orders.first().is_some_and(hidden) {
                    u.path.clear();
                }
                u.orders.retain(|order| !hidden(order));
            }
        }
        view
    }
}
