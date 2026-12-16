use super::*;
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
            Mode::Attack => Travel::Attack,
            _ => Travel::Normal,
        }
    }
}

impl Game {
    pub(super) fn unit(&self, id: u32) -> Option<&Unit> {
        self.state().units.iter().find(|u| u.id == id && u.alive())
    }
    pub(super) fn cards(&self) -> Vec<usize> {
        self.deck()
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                self.category == 0 || catalog().units[c.unit].category == CATEGORIES[self.category]
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub(super) fn clear_task(&mut self) {
        self.mode = Mode::Move;
        self.cancel_pointer();
        self.buying = None;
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
    pub(super) fn flush_wave(&mut self) {
        if self.wave.confirmed
            && self.can_order()
            && self.wave_cost() <= self.state().credits[self.team()]
        {
            let wave = std::mem::take(&mut self.wave);
            if !self.order(Order::Reinforce(wave.items)) {
                self.message("Wave rejected. Check the reserve and destination.");
            } else {
                self.message("Reinforcements ordered");
            }
        }
    }
    fn issue(&mut self, action: Command, queue: bool) {
        self.issue_groups([(self.selected.clone(), action)], queue);
    }

    /// A mixed selection may need different actions for different units.
    pub(super) fn issue_split(&mut self, test: fn(&Unit) -> bool, yes: Command, no: Command) {
        let (first, second) = self
            .selected
            .iter()
            .copied()
            .partition(|&id| self.unit(id).is_some_and(test));
        self.issue_groups([(first, yes), (second, no)], false);
    }

    fn issue_groups(&mut self, groups: impl IntoIterator<Item = (Vec<u32>, Command)>, queue: bool) {
        if self.selected.is_empty() {
            self.message("Select a unit first.");
            return;
        }
        let mut accepted = false;
        for (ids, action) in groups {
            if !ids.is_empty() {
                accepted |= self.order(Order::Command { ids, action, queue });
            }
        }
        if !accepted {
            self.message("No selected unit can take that order.");
        } else {
            self.history
                .first_order
                .get_or_insert(self.state().tick / HZ);
        }
        if !queue {
            self.clear_task();
        }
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
    fn blocked_ground(&mut self, pos: Point) {
        self.message(if self.map().ground(pos) {
            "No space here. Choose clear ground."
        } else {
            "Open water. Choose a bank or a crossing."
        });
    }
    pub(super) fn target(&mut self, pos: Point, queue: bool, contact: Option<u32>) {
        if !self.can_order() {
            return;
        }
        if pos.iter().any(|p| p.abs() > self.map().size * 0.5) {
            self.message("Outside the map. Stay inside the brass line.");
            return;
        }
        if self.buying.is_some() || !self.pending_group.is_empty() {
            let cards = self
                .buying
                .map_or_else(|| self.pending_group.clone(), |card| vec![card]);
            let deploy = self.state().phase == Phase::Lobby;
            let mut items: Vec<Reinforcement> = Vec::new();
            for &i in &cards {
                if self.available(i) <= items.iter().filter(|x| x.card == i).count() as u32 {
                    self.message("Not enough stock for that order.");
                    return;
                }
                if deploy && !self.state().deployable(self.team(), i, pos) {
                    self.message("Deploy on clear ground behind your line.");
                    return;
                }
                let kind = &catalog().units[self.deck().cards[i].unit].category;
                let pos = if !deploy && !matches!(kind.as_str(), "AIR" | "HEL") {
                    let Some(ground) = self.map().nearby_ground(pos) else {
                        self.blocked_ground(pos);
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
            if !queue {
                self.clear_task();
            }
            return;
        }
        let clicked = contact.and_then(|id| self.unit(id));
        let building = self.building_target(pos);
        let infantry = self
            .selected
            .iter()
            .filter_map(|&id| self.unit(id))
            .any(|u| {
                u.building.is_none()
                    && u.mounted.is_none()
                    && catalog().units[u.kind].can_be_transported
            });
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
                    .any(|u| matches!(catalog().units[u.kind].category.as_str(), "AIR" | "HEL"))
            {
                self.blocked_ground(pos);
                return;
            }
            match self.mode {
                Mode::Move => Command::Move(pos),
                Mode::Fast => Command::Fast(pos),
                Mode::Reverse => Command::Reverse(pos),
                Mode::Attack => Command::AttackMove(pos),
                Mode::Garrison => {
                    self.message("Choose a building to occupy.");
                    return;
                }
            }
        };
        self.issue(order, queue);
    }
    fn deploy_batch(&mut self, order: Order) {
        self.selecting = Some(self.state().next_id);
        if !self.order(order) {
            self.selecting = None;
            self.message("Check card stock and deployment credits.");
        }
    }
    pub(super) fn perform(&mut self, a: Action) {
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
                self.confirm = true;
                self.clear_task();
            }
            Action::Guide(page) => {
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
                self.options = !self.options;
                if !self.options {
                    self.settings.save();
                }
            }
            Action::Adjust(index, delta) => self.settings.adjust(index, delta),
            Action::Vote if self.view.connected && self.history.cursor.is_none() => {
                self.clear_task();
                if self.view.state.phase == Phase::Finished {
                    self.order(Order::Rematch);
                } else if self.state().phase == Phase::Lobby {
                    if !self.state().units.iter().any(|u| u.owner == self.team()) {
                        self.perform(Action::Starter);
                    }
                    if !self.order(Order::Ready) {
                        self.message("Complete deployment before starting.");
                    }
                }
            }
            Action::Inspect => self.inspect(),
            Action::ResetView => {
                self.zoom = 1.;
                self.focus = Vec2::ZERO;
            }
            Action::Focus(p) => {
                self.zoom = self.zoom.max(self.zoom_for_width(16_000.));
                self.focus_point(p);
            }
            Action::Zoom(v) => {
                self.zoom = (self.zoom * v).clamp(1., self.max_zoom());
                self.clamp_focus();
            }
            Action::Speed => self.speed = if self.speed >= 8 { 1 } else { self.speed * 2 },
            Action::Pause => {
                if self.paused
                    && self
                        .history
                        .cursor
                        .is_some_and(|i| i + 1 == self.history.frames.len())
                {
                    self.seek(0);
                }
                self.paused = !self.paused;
            }
            Action::Replay if !self.history.frames.is_empty() => {
                self.seek(0);
                self.paused = false;
                self.speed = 4;
                self.selected.clear();
            }
            Action::Scrub => {
                if let Some(p) = self.cursor
                    && self.history.cursor.is_some()
                {
                    let pct = ((p.x - self.size.x * 0.5 + 333.) / 666.).clamp(0., 1.);
                    self.seek((pct * (self.history.frames.len() - 1) as f32).round() as usize);
                }
            }
            Action::Seek(dir) => {
                if let Some(i) = self.history.cursor {
                    self.seek(i.saturating_add_signed(dir as isize));
                }
            }
            Action::EndReplay => {
                self.history.active = None;
                self.history.cursor = None;
                self.paused = false;
                self.speed = 1;
            }
            _ if !self.can_order() => {}
            Action::Select(id) if self.unit(id).is_some_and(|u| u.owner == self.team()) => {
                self.clear_task();
                self.selected = vec![id];
            }
            Action::All => {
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
                self.clear_task();
                self.selected.clear();
            }
            Action::Category(c) => {
                self.category = c;
                self.page = 0;
            }
            Action::Page(d) => self.page = cycle(self.page, d, self.cards().len().div_ceil(PAGE)),
            Action::Card(i) => {
                let toggle = self.buying == Some(i);
                self.clear_task();
                if toggle {
                    return;
                }
                if self.wave.confirmed {
                    self.message("Edit or clear your confirmed wave first.");
                    return;
                }
                if self.available(i) == 0 {
                    self.message("No stock left for this card.");
                    return;
                }
                if self.state().credits[self.team()] < self.deck().cards[i].cost()
                    && !self.wave.editing
                {
                    self.message("Waiting for funds. Use Plan wave to reserve.");
                    return;
                }
                self.buying = Some(i);
                self.selected.clear();
            }
            Action::Starter
                if self.state().phase == Phase::Lobby
                    && !self.state().units.iter().any(|u| u.owner == self.team())
                    && self.selecting.is_none() =>
            {
                self.clear_task();
                self.deploy_batch(Order::Starter);
            }
            Action::Group(i) => {
                self.clear_task();
                if self.state().phase == Phase::Lobby {
                    self.deploy_batch(Order::Group(i));
                } else if !self.wave.confirmed {
                    self.selected.clear();
                    self.pending_group = self.deck().groups[i].cards.clone();
                }
            }
            Action::Reset => {
                self.selecting = None;
                self.perform(Action::Clear);
                self.order(Order::ResetPlan);
            }
            Action::Plan => {
                self.clear_task();
                self.wave.editing = !self.wave.editing;
                self.wave.confirmed = false;
            }
            Action::ConfirmWave if !self.wave.items.is_empty() && self.wave_budget().is_some() => {
                self.clear_task();
                self.wave.editing = false;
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
                self.clear_task();
            }
            Action::Mode(mode)
                if self.state().phase == Phase::Playing
                    && (self.buying.is_some() || !self.pending_group.is_empty())
                    && mode != Mode::Garrison =>
            {
                self.mode = mode
            }
            Action::Mode(mode) => {
                self.clear_task();
                self.mode = mode;
            }
            Action::Command(Command::Unload) => self.issue_split(
                |u| u.building.is_some(),
                Command::Ungarrison,
                Command::Unload,
            ),
            Action::Command(c) => self.issue(c, false),
            Action::Target(p) => self.target(p, false, None),
            _ => {}
        }
    }
}
