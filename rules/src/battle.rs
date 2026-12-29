//! The fixed tick driver is the only owner of battle time. Both local and
//! remote orders go through the same seat, funds, phase and visibility checks.
use super::*;
use catalog::{UnitType, catalog};
use std::f32::consts::PI;
use std::sync::Arc;

pub(crate) mod assault;
pub(crate) mod battery;
pub(crate) mod bot;
mod clock;
mod combat;
pub use combat::{AircraftFall, PendingCrash, PendingShell, PendingShot};
mod deploy;
mod estimate;
pub(crate) mod feedback;
mod movement;
pub use movement::{DrivePreview, TrackedTurn, WheelRoute};
pub(crate) mod rail;
pub(crate) mod shelter;
mod sites;
pub(crate) mod smoke;
mod sorties;
mod supply;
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
    /// Hovering vehicles use elevated optics but retain their ground chassis,
    /// target class and weapons. Landed helicopters have a ground viewpoint.
    pub fn lookout(&self) -> maps::Lookout {
        if self.airborne() {
            maps::Lookout::Airborne
        } else if self.data().skimmer() {
            maps::Lookout::Skimmer
        } else {
            maps::Lookout::Ground
        }
    }
    pub fn plane(&self) -> bool {
        self.data().category == "AIR"
    }
    fn on_foot(&self) -> bool {
        self.data().can_be_transported && self.data().capacity == 0 && !self.data().towed()
    }
    fn leaves_wreck(&self) -> bool {
        self.data().leaves_wreck() && self.mounted.is_none()
    }
}

impl Default for State {
    fn default() -> Self {
        let all = catalog();
        let decks = [0, 1].map(|team| all.starters[all.starter_for_seat(team, 0)].clone());
        Self::fresh(1, 0, DEFAULT_DIFFICULTY, decks)
    }
}

impl State {
    /// Undamaged authored roofs are identical on all peers of this build.
    pub fn initial_buildings(map_id: usize) -> &'static [f32] {
        use std::sync::OnceLock;
        static HP: [OnceLock<Vec<f32>>; maps::COUNT] = [const { OnceLock::new() }; maps::COUNT];
        HP[map_id].get_or_init(|| {
            let map = maps::get(map_id);
            (0..map.site_count())
                .map(|i| sites::authored_integrity(map.roof(i).unwrap().1, map.size))
                .collect()
        })
    }
    fn fresh(round: u32, map_id: usize, difficulty: usize, decks: [Deck; 2]) -> Self {
        let map = maps::get(map_id);
        let remaining = decks
            .each_ref()
            .map(|d| d.cards.iter().map(|c| c.quantity).collect());
        let buildings = Self::initial_buildings(map_id).to_vec();
        Self {
            round,
            host_on_ember: false,
            lobby_allies: false,
            view_team: None,
            phase: Phase::Lobby,
            tick: 0,
            ready: [false; 2],
            cpu_opponent: false,
            scores: [0; 2],
            credits: [START_CREDITS; 2],
            kills: [0; 2],
            map_id,
            difficulty,
            decks,
            remaining,
            units: Vec::new(),
            wrecks: Vec::new(),
            pings: Vec::new(),
            combat: Vec::new(),
            shells: Vec::new(),
            guidance: Vec::new(),
            flares: Vec::new(),
            falls: Vec::new(),
            pending_crashes: Vec::new(),
            pending_shells: Vec::new(),
            pending_shots: Vec::new(),
            smoke: Vec::new(),
            canisters: Vec::new(),
            combat_history: None,
            zones: vec![Control::default(); map.zones.len()],
            buildings,
            building_damage: Default::default(),
            terrain: Default::default(),
            defenses: Vec::new(),
            winner: None,
            deliveries: Vec::new(),
            trains: Vec::new(),
            hangar: Vec::new(),
            cpu: Vec::new(),
            relay: None,
            zone_shift: 0,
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
    pub fn side(&self, owner: usize) -> usize {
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
        (0..if self.cpu_opponent { 1 } else { 2 })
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

    fn finish(&mut self, winner: Option<usize>) {
        self.phase = Phase::Finished;
        self.winner = winner;
        self.pings.clear();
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
            || difficulty >= DIFFICULTIES.len()
            || self.team_size(team) >= TEAM_LIMIT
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
        if !human && !self.lobby_allies && !self.bot_opening(self.cpu.len() + 1) {
            self.cpu.pop();
            return false;
        }
        true
    }

    pub fn team_size(&self, team: usize) -> usize {
        (0..self.cpu.len() + 2)
            .filter(|&s| self.team(s) == team)
            .count()
    }

    /// The room authenticates the caller. CPU players and other human seats
    /// keep their team, deck and identity even if a side becomes empty.
    pub fn switch_lobby_team(&mut self, seat: usize) -> bool {
        let human = |owner: usize| owner < 2 || self.cpu.get(owner - 2).is_none_or(|c| c.human);
        if self.phase != Phase::Lobby
            || self.view_team.is_some()
            || !self.votes_empty()
            || !self.human_seats().contains(&seat)
            || self.team_size(1 - self.team(seat)) >= TEAM_LIMIT
            || self.units.iter().any(|u| human(u.owner))
            || self.hangar.iter().any(|u| human(u.owner))
        {
            return false;
        }
        if seat < 2 {
            if seat == 0 {
                self.host_on_ember = !self.host_on_ember;
                self.decks.swap(0, 1);
            }
            self.lobby_allies = !self.lobby_allies;
            self.reset_battle(self.map_id, self.difficulty, false);
        } else {
            self.cpu[seat - 2].team ^= 1;
        }
        true
    }

    /// Battle accounts reserve one primary commander on each side. If both
    /// original primaries now share a side, exchange the second account with
    /// an opposing commander. The room keeps each connection's original ID.
    /// Returns the seat now using battle account 1, or None for an empty team.
    pub fn prepare_deployment(&mut self) -> Option<usize> {
        if !self.lobby_allies {
            return Some(1);
        }
        let team = self.team(0);
        let index = self.cpu.iter().position(|c| c.team != team)?;
        let opposing = &mut self.cpu[index];
        opposing.team = team;
        std::mem::swap(&mut self.decks[1 - team], &mut opposing.deck);
        std::mem::swap(&mut self.difficulty, &mut opposing.difficulty);
        let was_bot = self.cpu_opponent;
        self.cpu_opponent = !opposing.human;
        opposing.human = !was_bot;
        self.lobby_allies = false;
        self.reset_battle(self.map_id, self.difficulty, false);
        Some(index + 2)
    }

    fn reset_battle(&mut self, map: usize, difficulty: usize, rematch: bool) {
        let mut decks = self.decks.clone();
        if rematch {
            decks.swap(0, 1);
        }
        let mut next = Self::fresh(self.round + u32::from(rematch), map, difficulty, decks);
        next.cpu_opponent = self.cpu_opponent;
        next.host_on_ember = self.host_on_ember;
        next.lobby_allies = self.lobby_allies;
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
            if automated && !next.lobby_allies {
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
        if self.view_team.is_some()
            || self.phase != Phase::Playing && ready && !matches!(order, Order::Ping { .. })
            || self.lobby_allies
                && !(seat == 0
                    && matches!(
                        order,
                        Order::Setup { .. } | Order::AddCpu { .. } | Order::Deck(_)
                    ))
        {
            return 0;
        }
        let team = self.team(seat);
        let owner = if seat < 2 { team } else { seat };
        match (self.phase, order) {
            (Phase::Lobby | Phase::Playing, Order::Ping { kind, pos }) => {
                if seat == 1 && self.cpu_opponent
                    || !inside(pos, [0.; 2], [self.map().size; 2])
                    || self
                        .pings
                        .iter()
                        .any(|p| p.owner == owner && p.age < PING_COOLDOWN)
                {
                    return 0;
                }
                self.pings.retain(|p| p.owner != owner);
                self.pings.push(TeamPing {
                    owner,
                    sender: seat,
                    kind,
                    pos,
                    age: 0,
                });
            }
            (Phase::Playing, Order::Forfeit) => {
                self.finish(Some(1 - team));
            }
            (
                Phase::Lobby,
                Order::AddCpu {
                    team,
                    deck,
                    difficulty,
                },
            ) if seat == 0 => return usize::from(self.add_cpu(team, deck, difficulty)),
            (Phase::Lobby, Order::Setup { map, difficulty })
                if seat == 0
                    && map < maps::COUNT
                    && difficulty < DIFFICULTIES.len()
                    && self.votes_empty() =>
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
            (Phase::Lobby, Order::RefundPlane(id)) => {
                let Some(i) = self
                    .hangar
                    .iter()
                    .position(|a| a.id == id && a.owner == owner)
                else {
                    return 0;
                };
                let card = self.hangar.remove(i).card;
                self.refund_card(owner, card);
            }
            (Phase::Lobby, Order::ResetPlan) => self.reset_deployment(owner),
            (Phase::Lobby, Order::Starter) => return usize::from(self.deploy_starter(owner)),
            (Phase::Lobby | Phase::Playing, Order::BuyPlane(card)) => {
                return usize::from(self.buy_plane(owner, card));
            }
            (Phase::Lobby | Phase::Playing, Order::Buy { card, pos }) => {
                return usize::from(self.purchase(owner, &[(card, pos)]));
            }
            (Phase::Playing, Order::SendTrain) => return usize::from(self.send_train(owner)),
            (Phase::Playing, Order::RefundTrain) => return usize::from(self.refund_train(owner)),
            (Phase::Playing, Order::Rail(wave)) => {
                return usize::from(self.book_train(owner, &wave, None));
            }
            (Phase::Playing, Order::RailTo { station, batch }) => {
                return usize::from(self.book_train(owner, &batch, Some(station)));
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
            (
                Phase::Playing,
                Order::LaunchPlanes {
                    ids,
                    pos,
                    gate,
                    movement,
                },
            ) => return usize::from(self.launch_planes(owner, &ids, pos, gate, movement)),
            (Phase::Playing, Order::Wave(wave)) => return usize::from(self.purchase(owner, &wave)),
            (
                Phase::Lobby | Phase::Playing,
                Order::MoveFacing {
                    id,
                    movement,
                    dest,
                    heading,
                    queue,
                },
            ) => {
                return usize::from(self.move_facing(
                    owner,
                    id,
                    movement,
                    dest,
                    Facing::Heading(heading),
                    queue,
                ));
            }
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
                return self.toggle_fire_count(owner, &ids);
            }
            (
                Phase::Lobby | Phase::Playing,
                Order::Formation {
                    movement,
                    slots,
                    queue,
                },
            ) => {
                return self.drawn_formation_count(owner, movement, &slots, queue);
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
        self.pings.retain_mut(|p| {
            p.age += 1;
            p.age < PING_TICKS
        });
        if self.phase != Phase::Playing {
            return;
        }
        for i in 0..self.cpu.len() {
            if !self.cpu[i].human {
                self.think(i + 2, self.cpu[i].difficulty);
            }
        }
        self.tick += 1;
        self.advance_smoke();
        if let Some(history) = &mut self.combat_history {
            for stream in Arc::make_mut(history) {
                stream.expire(self.tick);
            }
        }
        self.advance_units();
        self.survey_wrecks();
        self.advance_shelter();
        // Stagger discovery as units enter an old bombardment zone.
        if self.combat_history.is_some() {
            for i in (self.tick as usize % HZ as usize..self.terrain.craters().len())
                .step_by(HZ as usize)
            {
                for team in 0..2 {
                    if self.terrain.unseen(i, team)
                        && self.observes_ground(team, self.terrain.craters()[i].pos)
                    {
                        self.terrain.reveal(i, team);
                    }
                }
            }
        }
        self.score();
        self.advance_trains();
        self.deliver();
    }

    // Check new losses immediately and revisit older sites once a second.
    // A spotter may have witnessed the kill and died in the same salvo.
    fn survey_wrecks(&mut self) {
        // Shells can clear old hulls on the same tick that new ones appear.
        let previous = self.wrecks.partition_point(|w| w.tick < self.tick);
        let older = (self.tick as usize % HZ as usize..previous).step_by(HZ as usize);
        for i in older.chain(previous..self.wrecks.len()) {
            let wreck = self.wrecks[i];
            for team in 0..2 {
                if wreck.seen[team] {
                    continue;
                }
                let witnessed = i >= previous
                    && self
                        .combat_history
                        .as_ref()
                        .is_some_and(|streams| streams[team].witnessed_loss(wreck));
                if witnessed || self.observes_ground(team, wreck.pos) {
                    self.wrecks[i].seen[team] = true;
                }
            }
        }
    }

    /// A dismounted squad can shelter up to four metres beyond the hull.
    /// A fresh wreck cannot protect another target from the blast that made it.
    pub fn wreck_cover(&self, pos: Point) -> bool {
        self.sheltering_wreck(pos).is_some()
    }

    pub fn sheltering_wreck(&self, pos: Point) -> Option<&Wreck> {
        self.nearest_wreck(pos, 4.).map(|i| &self.wrecks[i])
    }

    fn nearest_wreck(&self, pos: Point, margin: f32) -> Option<usize> {
        self.wrecks
            .iter()
            .enumerate()
            .filter(|(_, w)| w.tick < self.tick)
            .filter_map(|(i, w)| {
                let d = glam::Vec2::from(w.pos).distance_squared(pos.into());
                (d <= (w.radius() + margin).powi(2)).then_some((d, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }

    /// Gameplay must not reveal hidden units, their cargo, planned moves,
    /// unreleased purchases or the host's random stream to the remote client.
    pub fn for_seat(&self, seat: usize) -> Self {
        if seat >= 2 && !self.cpu.get(seat - 2).is_some_and(|c| c.human) {
            return Self::default();
        }
        let team = self.team(seat);
        let mut view = self.clone();
        view.pings.retain(|p| self.side(p.owner) == team);
        view.terrain = self.terrain.observed(team);
        view.wrecks.retain_mut(|wreck| {
            let known = wreck.seen[team];
            wreck.seen = [false; 2];
            known
        });
        view.pending_shells.clear();
        view.pending_shots.clear();
        view.pending_crashes.clear();
        view.smoke
            .retain(|c| c.team == team || self.sees_smoke(team, c.pos));
        view.canisters.retain(|c| {
            c.team == team
                || self.observes_ground(team, c.origin) && self.observes_ground(team, c.pos)
        });
        if let Some(history) = view.combat_history.take() {
            // Cloning the host state shares history. Copy only this team's cues.
            view.combat.clone_from(&history[team].events);
            view.flares.clone_from(&history[team].flares);
            view.falls.clone_from(&history[team].falls);
            view.shells = self.shell_sightings(team);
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
            for p in &mut view.pings {
                p.owner = normalize(p.owner);
            }
            for report in &mut view.combat {
                if let Some(source) = &mut report.source {
                    source.unit.owner = normalize(source.unit.owner);
                    if let ShotStage::Flying {
                        target: Some(unit), ..
                    } = &mut source.stage
                    {
                        unit.owner = normalize(unit.owner);
                    }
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
            for train in &mut view.trains {
                train.owner = normalize(train.owner);
                for cargo in &mut train.cargo {
                    cargo.owner = train.owner;
                }
            }
            for d in &mut view.deliveries {
                d.owner = normalize(d.owner);
            }
        }
        view.decks[1 - team] = catalog().starters[0].clone();
        view.remaining[1 - team].clear();
        view.credits[1 - team] = 0;
        view.trains.retain(|t| t.owner == team);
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
        view.units.retain(|u| {
            u.team == team
                || (self.phase != Phase::Lobby
                    && (self.visible(u)
                        || u.hitched()
                            && u.mounted
                                .and_then(|id| self.index(id))
                                .is_some_and(|i| self.visible(&self.units[i]))))
        });
        // Retain indices for pending orders. Unseen works disclose neither
        // coordinates nor integrity, including when their occupants disappear.
        for (i, d) in view.defenses.iter_mut().enumerate() {
            let id = self.map().site_count() + i;
            if !view.units.iter().any(|u| u.building == Some(id))
                && !self.observes_ground(team, d.pos)
            {
                d.pos = self.map().entries[team][0];
                d.heading = 0.;
                d.heavy = false;
                view.buildings[id] = 0.;
            }
        }
        let visible: Vec<_> = view.units.iter().map(|u| u.id).collect();
        view.guidance = self.visible_guidance(team, &visible);
        for u in &mut view.units {
            u.close.filter(u.owner == team);
            u.movement_residual = [0.; 2];
            u.drive_bearing = 0.;
            u.braking = false;
            u.wheel_route = None;
            u.tracked_turn = None;
            u.last_step = [0.; 2];
            u.cover_plan = None;
            u.hover_station = None;
            u.defense_heading = None;
            u.last_tow = None;
            // Preserve a friendly squad’s exposure timer without sharing the aim point
            // or any pre-contact shot history from opponents.
            u.shot = u
                .shot
                .filter(|_| u.owner == team && u.team == team && u.exposure_ticks(self.tick) > 0)
                .map(|(when, _)| (when, u.pos));
            u.plane_launch = None;
            u.battery.answered.clear();
            if u.owner != team {
                u.smoke_spent = false;
                u.auto_smoke_disabled = false;
                u.auto_evade_disabled = false;
                u.flares_spent = false;
                u.auto_refill = false;
            }
            u.retaliate = None;
            u.scan = 0;
            if u.team != team || u.owner != team {
                u.battery = Battery::default();
                u.air_slot = None;
                u.timers.clear();
                u.weapons.clear();
                u.target = None;
                u.aim = 0;
            } else {
                // A contact may have moved out of sight later in this tick.
                let hidden = |id| visible.binary_search(&id).is_err();
                if u.target.is_some_and(hidden) {
                    u.target = None;
                    u.aim = 0;
                }
                for weapon in &mut u.weapons {
                    weapon.scan = 0;
                    weapon.pivoting = false;
                    if weapon.target.is_some_and(hidden) {
                        weapon.target = None;
                        weapon.bearing = None;
                        weapon.turning = false;
                        weapon.aim = 0;
                        weapon.required = 0;
                    }
                }
            }
            if u.team != team {
                u.orders.clear();
                u.path.clear();
                u.card = 0;
                u.ammo.clear();
                u.return_fire = false;
                u.returning = false;
                u.supply = 0;
                u.smoke_service = 0;
                u.refill_ticks = 0;
                u.supply_points = 0;
                u.elapsed = 0;
            } else {
                let hidden = |order: &Action| match *order {
                    Action::Attack(id) => visible.binary_search(&id).is_err(),
                    Action::AttackBuilding(b) | Action::Garrison(b) => {
                        b >= self.map().site_count()
                            && view.buildings.get(b).is_none_or(|&hp| hp <= 0.)
                    }
                    _ => false,
                };
                if u.orders.first().is_some_and(hidden) {
                    u.path.clear();
                }
                u.orders.retain(|order| !hidden(order));
            }
        }
        view
    }

    // Authored buildings are public. Orders must not locate a hidden field
    // position by guessing its stable site ID.
    fn known_site(&self, team: usize, b: usize) -> bool {
        let fixed = self.map().site_count();
        b < fixed
            || self.defenses.get(b - fixed).is_some_and(|d| {
                self.observes_ground(team, d.pos)
                    || self.units.iter().any(|u| {
                        u.building == Some(b) && u.present() && (u.team == team || self.visible(u))
                    })
            })
    }

    fn ground_lane(&self, observer: &Unit, pos: Point, range: f32) -> bool {
        !smoke_blocks(&self.smoke, observer.pos, pos)
            && self
                .map()
                .ground_visible_from(observer.lookout(), observer.pos, pos, range, |i| {
                    self.buildings[i] > 0.
                })
    }

    pub fn observes_ground(&self, team: usize, pos: Point) -> bool {
        self.units.iter().any(|u| {
            u.present()
                && !u.train()
                && u.team == team
                && u.data()
                    .ground_sight()
                    .is_some_and(|r| distance(u.pos, pos) <= r && self.ground_lane(u, pos, r))
        })
    }
}
