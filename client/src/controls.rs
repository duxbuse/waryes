use super::*;
use bevy::{
    clipboard::Clipboard,
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
};

mod eligibility;
mod pointer;

// An unused press becomes a single order on release. Once an order
// has used the press, releasing the key ends the repeat instead.
#[derive(Clone, Copy)]
enum TravelKey {
    Pressed(Hotkey),
    Tapped,
    Repeating(Hotkey),
}

#[derive(Clone, Copy)]
enum InspectHold {
    Button,
    Key(Hotkey),
}

#[derive(Clone, Copy)]
pub(super) struct ArtilleryPreview {
    pub center: Point,
    pub radius: f32,
    pub guided: bool,
}

pub(crate) struct FacingDrag {
    pub id: u32,
    pub origin: Point,
    pub direction: Vec2,
    pub in_place: bool,
    pub queued: bool,
}

#[derive(Default)]
pub(super) struct Gestures {
    pub(super) artillery: Option<ArtilleryPreview>,
    now: f64,
    group: Option<(usize, f64)>,
    click: Option<(u32, f64)>,
    pub(super) cycle: Vec<Vec<u32>>,
    travel_key: Option<TravelKey>,
    pub(super) queue_fire: bool,
    queue_held: bool,
    stroke: Option<pointer::Stroke>,
    before_drag: Vec<u32>,
    deployment_pick: Option<u32>,
    supply_click: Option<u32>,
    dragging_box: bool,
    additive_drag: bool,
    pub(super) ui_press: Option<hud::Target>,
    pub(super) zoom: Option<camera::WheelZoom>,
    following: Option<(u32, InspectHold)>,
    roster_lines: f32,
}

impl Game {
    pub(super) fn max_zoom(&self) -> f32 {
        self.zoom_for_width(120.)
    }
    pub(super) fn waypoint(&self, p: Vec2) -> Option<u32> {
        self.state()
            .units
            .iter()
            // A click on the roof selects the building's entire garrison.
            // Individual occupants remain selectable through their IN tags.
            .filter(|u| u.alive() && (u.mounted.is_none() || u.hitched()) && u.building.is_none())
            .filter_map(|u| {
                let pos = field::miniature_position(self, u);
                let offset = p - field::unit_anchor(self, u, pos.into());
                let dist = offset.length();
                (dist < 19. || field::over_behemoth(self, u, offset))
                    .then_some((u.mounted.unwrap_or(u.id), dist))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }
    pub(super) fn selected_orders(&self) -> bool {
        !self.selected.is_empty() && self.can_order()
    }

    pub(super) fn placing(&self) -> bool {
        !self.selected_planes.is_empty() || self.buying.is_some()
    }

    pub(super) fn cycle_type(&mut self) -> bool {
        self.select_type(None)
    }

    pub(super) fn select_type(&mut self, kind: Option<usize>) -> bool {
        let mut cycle = std::mem::take(&mut self.gestures.cycle);
        for group in &mut cycle {
            group.retain(|&id| {
                self.unit(id)
                    .is_some_and(|u| u.mounted.is_none() && u.owner == self.team())
            });
        }
        cycle.retain(|group| !group.is_empty());
        if cycle.first() != Some(&self.selected) {
            cycle.clear();
            let mut kinds = Vec::new();
            for &id in &self.selected {
                let Some(u) = self.unit(id) else { continue };
                let at = kinds
                    .iter()
                    .position(|&kind| kind == u.kind)
                    .unwrap_or_else(|| {
                        kinds.push(u.kind);
                        cycle.push(Vec::new());
                        kinds.len() - 1
                    });
                cycle[at].push(id);
            }
        }
        if cycle.len() < 2 {
            return false;
        }
        let at = match kind {
            None => 1,
            Some(kind) => {
                let Some(i) = cycle
                    .iter()
                    .position(|ids| self.unit(ids[0]).is_some_and(|u| u.kind == kind))
                else {
                    self.gestures.cycle = cycle;
                    return false;
                };
                i
            }
        };
        cycle.rotate_left(at);
        self.clear_task();
        self.manual_selection();
        self.selected.clone_from(&cycle[0]);
        self.gestures.cycle = cycle;
        true
    }

    fn recall(&mut self, n: usize) {
        let ids: Vec<_> = self.groups[n]
            .iter()
            .copied()
            .filter(|&id| {
                self.unit(id)
                    .is_some_and(|u| u.owner == self.team() && u.mounted.is_none())
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        self.clear_task();
        self.manual_selection();
        self.selected = ids;
        self.gestures.cycle.clear();
        if self
            .gestures
            .group
            .is_some_and(|(old, t)| old == n && self.gestures.now - t < 0.3)
        {
            let center = self
                .selected
                .iter()
                .filter_map(|&id| self.unit(id))
                .map(|u| Vec2::from(u.pos))
                .sum::<Vec2>()
                / self.selected.len() as f32;
            self.perform(Action::Focus(center.into()));
        }
        self.gestures.group = Some((n, self.gestures.now));
    }

    /// Card slots count from the current page. Category slots skip empty categories.
    fn deck_key(&mut self, slot: usize, category: bool) -> Option<Action> {
        if category {
            return (1..orders::CATEGORIES.len())
                .filter(|&i| {
                    self.deck().cards.iter().enumerate().any(|(n, c)| {
                        catalog().units[c.unit].category == orders::CATEGORIES[i]
                            && self.available(n) > 0
                    })
                })
                .nth(slot)
                .map(Action::Category);
        }
        let (row, card) = self
            .cards()
            .into_iter()
            .enumerate()
            .skip(self.page * orders::PAGE)
            .filter(|&(_, i)| self.available(i) > 0)
            .nth(slot)?;
        self.page = row / orders::PAGE;
        Some(Action::Card(card))
    }

    pub(super) fn choosing_destination(&self) -> bool {
        self.placing() || self.mode != Mode::Move || self.gestures.travel_key.is_some()
    }

    pub(super) fn choose_mode(&mut self, mode: Mode) {
        // Default Move selects on left-click. Explicit Move takes a destination
        // on either button. M during a pending order still cancels that order.
        let move_once =
            mode == Mode::Move && !self.choosing_destination() && self.selected_orders();
        self.clear_task();
        self.mode = mode;
        if move_once {
            self.gestures.travel_key = Some(TravelKey::Tapped);
        }
    }

    pub(super) fn reset_travel(&mut self) {
        self.gestures.queue_fire = false;
        self.gestures.travel_key = None;
        // A one-shot modifier can expire while Shift keeps the card armed.
        self.mode = if self.state().phase == Phase::Playing && self.buying.is_some() {
            Mode::Fast
        } else {
            Mode::Move
        };
    }

    pub(super) fn finish_target(&mut self, queued: bool) {
        if !queued {
            self.clear_placement();
        }
        match self.gestures.travel_key {
            Some(TravelKey::Pressed(key) | TravelKey::Repeating(key))
                if self.placing() || !self.selected.is_empty() =>
            {
                self.gestures.travel_key = Some(TravelKey::Repeating(key));
            }
            None if queued => {}
            _ => self.reset_travel(),
        }
    }

    fn update_travel_key(&mut self, keys: &ButtonInput<KeyCode>) {
        let Some(key) = self.gestures.travel_key else {
            return;
        };
        if !self.can_order() || self.selected.is_empty() && !self.placing() {
            self.reset_travel();
            return;
        }
        match key {
            TravelKey::Pressed(k) | TravelKey::Repeating(k) if !self.held(k, keys) => {
                // The current right-click or formation still needs its mode
                // until mouse-up, even when it is one of several orders.
                if matches!(key, TravelKey::Repeating(_)) && !self.order_in_progress() {
                    self.reset_travel();
                } else {
                    self.gestures.travel_key = Some(TravelKey::Tapped);
                }
            }
            _ => {}
        }
    }

    // Tactical buttons and shortcuts share the same queue modifier. A
    // queued fire shortcut remembers Shift until the target is picked.
    fn tactical_action(&mut self, action: Action, queue: bool) -> Option<Action> {
        match action {
            Action::Command(action @ (Command::Unload | Command::Refill)) if queue => self
                .issue_selection(Order::Command {
                    ids: self.selected.clone(),
                    action,
                    queue: true,
                }),
            Action::Mode(Mode::AttackGround) if queue => {
                self.choose_mode(Mode::AttackGround);
                self.gestures.queue_fire = true;
                self.message("Queued fire");
            }
            _ => return Some(action),
        }
        None
    }

    fn keyboard_action(&mut self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        self.gestures.queue_held = self.held(Hotkey::Queue, keys);
        let action = self.keyboard(keys)?;
        let action = self.tactical_action(action, self.gestures.queue_held)?;
        // Apply movement before picking the destination in this same frame.
        // A travel key can also modify an existing formation or placement.
        if let Action::Mode(mode) = action {
            if matches!(mode, Mode::Fast | Mode::Reverse) {
                self.mode = mode;
            } else {
                self.perform(action);
            }
            return None;
        }
        Some(action)
    }

    fn keyboard(&mut self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use Hotkey as H;
        if self.options && self.key_editor.is_some() {
            self.capture_key(keys);
            return None;
        }
        self.update_travel_key(keys);
        let scope = self.key_scope();
        let bindings = &self.settings.keys;
        let key = |h| bindings.pressed(h, keys, scope);
        let help = key(H::Help);
        if key(H::Back) && self.gestures.ui_press.take().is_some() {
            return None;
        }
        if key(H::Back) && self.drag.is_some() {
            let mut previous = std::mem::take(&mut self.gestures.before_drag);
            previous.retain(|&id| {
                self.unit(id)
                    .is_some_and(|u| u.present() && u.owner == self.team())
            });
            self.inspected = None;
            self.selected_building = None;
            self.selected = previous;
            self.gestures.click = None;
            self.cancel_pointer();
            return None;
        }
        if self.airwing {
            return (key(H::Back) || key(H::Airwing)).then_some(Action::Airwing);
        }
        if key(H::Airwing) && self.can_order() {
            return Some(Action::Airwing);
        }
        if self.options {
            return (key(H::Back) || key(H::Accept)).then_some(Action::Settings);
        }
        if self.room == Room::Editor && self.armoury.input(keys, bindings) {
            return None;
        }
        if self.can_order() {
            for (first, count, offset, category) in [
                (H::Category1, 8, 0, true),
                (H::Card1, 12, 0, false),
                (H::Quick4, 9, 3, false),
            ] {
                if let Some(i) = H::slots(first, count).iter().position(|&h| key(h)) {
                    return self.deck_key(i + offset, category);
                }
            }
        }
        if key(H::Diagnostics) {
            self.diagnostics = if self.diagnostics.is_some() {
                None
            } else {
                Some(String::new())
            };
            return None;
        }
        if self.guide.is_some() {
            return (key(H::Back) || key(H::Guide) || key(H::Accept) || help)
                .then_some(Action::Guide(None));
        }
        if help && self.field_open() && !self.options && !self.confirm {
            return Some(Action::Guide(Some(2)));
        }
        if !self.options && self.room != Room::Editor && key(H::Guide) {
            return Some(Action::Guide(Some(0)));
        }
        if self.in_lobby() && self.deck_menu.is_some() {
            return key(H::Back).then_some(Action::DeckPage(0));
        }
        if key(H::Back) {
            return Some(if self.confirm {
                Action::Resume
            } else if self.history.cursor.is_some() {
                Action::EndReplay
            } else if self.choosing_destination() || self.order_in_progress() {
                self.clear_task();
                return None;
            } else if self.inspected.is_some() || self.selected_building.is_some() {
                Action::Clear
            } else if self.can_order() && self.roster_open && !self.docked() {
                Action::Roster
            } else if self.in_match() {
                if self.field_open() {
                    Action::Menu
                } else {
                    Action::Leave
                }
            } else {
                Action::Back
            });
        }
        if self.confirm {
            return (key(H::Menu) || key(H::Accept)).then_some(Action::Resume);
        }
        if self.view.can_deploy && key(H::Accept) {
            return Some(Action::OpenDeployment);
        }
        if !self.in_match() {
            if key(H::Join) && self.room != Room::Editor {
                return Some(Action::Join);
            }
            if key(H::Accept) {
                return match self.room {
                    Room::Home => Some(Action::Setup),
                    Room::Setup => Some(Action::Launch(self.setup_room())),
                    _ => None,
                };
            }
            return None;
        }
        if key(H::Menu) && self.field_open() {
            return Some(Action::Menu);
        }
        if self.field_open() {
            if key(H::ResetView) {
                return Some(Action::ResetView);
            }
            if key(H::Inspect) {
                return Some(Action::Inspect);
            }
            if key(H::Cycle) {
                if self.can_order() && self.cycle_type() {
                    return None;
                }
                return Some(Action::Inspect);
            }
        }
        if self.history.cursor.is_some() {
            return if key(H::ReplayPause) {
                Some(Action::Pause)
            } else if key(H::Rewind) {
                Some(Action::Seek(-crate::replay::SEEK_SECONDS))
            } else if key(H::Forward) {
                Some(Action::Seek(crate::replay::SEEK_SECONDS))
            } else {
                None
            };
        }
        if key(H::Accept) && self.view.connected && self.state().phase != Phase::Playing {
            return Some(Action::Vote);
        }
        // A ready player can still coordinate during deployment. Pinging
        // leaves any active placement, drag or queued command untouched.
        if self.view.connected
            && let Some((_, kind)) = H::PINGS.into_iter().find(|&(h, _)| key(h))
        {
            let cursor = self.cursor.filter(|&p| !hud::show_at(self, p))?;
            let pos = self
                .minimap_point(cursor)
                .or_else(|| self.cursor_terrain().map(Into::into))?;
            self.order(Order::Ping { kind, pos });
            return None;
        }
        if key(H::Pause) && self.room == Room::Practice && self.state().phase == Phase::Playing {
            return Some(Action::Pause);
        }
        if !self.can_order() {
            return None;
        }
        if let Some(n) = H::slots(H::Save0, 10).iter().position(|&h| key(h)) {
            if self.inspected.is_none() && self.selected_building.is_none() {
                self.groups[n] = self.selected.clone();
            }
            return None;
        }
        if let Some(n) = H::slots(H::Recall0, 10).iter().position(|&h| key(h)) {
            self.recall(n);
            return None;
        }
        if key(H::SelectAll) {
            return Some(Action::All);
        }
        if key(H::Starter) && self.state().phase == Phase::Lobby {
            return Some(Action::Starter);
        }
        if (self.state().phase == Phase::Lobby && (key(H::Refund) || key(H::RefundAlt)))
            || (self.state().phase == Phase::Playing && key(H::Sell))
        {
            return self.shortcut(Action::Command(Command::Sell));
        }
        if key(H::Evac) && self.state().phase == Phase::Playing {
            return self.shortcut(Action::Command(Command::Evacuate));
        }
        if key(H::Fire) && !self.selected.is_empty() {
            return self.shortcut(Action::Command(Command::ReturnFire(!self.holding_fire())));
        }
        let travel =
            self.selected_orders() || self.state().phase == Phase::Playing && self.placing();
        let movement = if travel && key(H::Reverse) {
            Some((H::Reverse, Mode::Reverse))
        } else if travel && key(H::Fast) {
            Some((H::Fast, Mode::Fast))
        } else {
            None
        };
        if let Some((code, mode)) = movement {
            let action = self.shortcut(Action::Mode(mode))?;
            self.gestures.travel_key = Some(if self.held(code, keys) {
                TravelKey::Pressed(code)
            } else {
                TravelKey::Tapped
            });
            return Some(action);
        }
        if self.selected_orders() {
            if key(H::Reposition) && self.state().phase == Phase::Lobby {
                return Some(Action::Mode(Mode::Reposition));
            }
            if key(H::Smoke) && self.state().phase == Phase::Playing {
                // Keep the key on manual aircraft even after firing. A second
                // press must not spend a mixed selection's vehicle smoke.
                if self
                    .controlled_selection()
                    .any(|u| u.present() && u.can_fly() && u.auto_evade_disabled)
                {
                    return self.shortcut(Action::Command(Command::Flares));
                }
                if let Some(action) = self.smoke_shortcut() {
                    return Some(action);
                }
                self.message(if self.controlled_selection().all(Unit::can_fly) {
                    "Turn off Auto evade to fire flares"
                } else if self.controlled_selection().any(|u| u.smoke_spent) {
                    "Smoke depleted"
                } else {
                    "No smoke available"
                });
                self.order_feedback.reject(None);
                return None;
            }
            if key(H::Ground) {
                return self.shortcut(Action::Mode(Mode::AttackGround));
            }
            if key(H::UnloadAt) {
                return self.shortcut(Action::Mode(Mode::UnloadAt));
            }
            if key(H::Stop) {
                return self.shortcut(Action::Command(Command::Stop));
            }
            if key(H::Dig) {
                return self.shortcut(Action::Command(Command::DigIn));
            }
        }
        [
            (H::Move, Action::Mode(Mode::Move)),
            (H::Unload, Action::Command(Command::Unload)),
        ]
        .into_iter()
        .find(|(k, _)| key(*k))
        .and_then(|(_, action)| self.shortcut(action))
    }
    fn camera(&mut self, c: &Controls, dt: f32) {
        let wheel = c
            .scroll
            .to_lines(&Default::default())
            .delta
            .y
            .clamp(-4., 4.);
        let blocked = self.confirm || self.options || self.guide.is_some();
        let grabbing = c.buttons.pressed(MouseButton::Middle);
        let pointer_buttons = [MouseButton::Left, MouseButton::Right];
        let pointing = self.drag.is_some()
            || self.gestures.stroke.is_some()
            || c.buttons.any_pressed(pointer_buttons)
            || c.buttons.any_just_pressed(pointer_buttons);
        if self.room == Room::Editor
            && !blocked
            && !self.airwing
            && wheel != 0.
            && self.gestures.ui_press.is_none()
            && !pointing
            && !grabbing
            && let Some(cursor) = self.cursor
        {
            self.armoury
                .zoom_muster(self.size, cursor, self.wheel_factor(wheel));
        }
        if !self.field_open() || blocked || self.airwing && self.state().phase != Phase::Playing {
            self.gestures.zoom = None;
            self.gestures.roster_lines = 0.;
            self.gestures.following = None;
            return;
        }
        if let Some((id, source)) = self.gestures.following {
            let held = match source {
                InspectHold::Button => c.buttons.pressed(MouseButton::Left),
                InspectHold::Key(key) => self.held(key, &c.keys),
            };
            if held && let Some(pos) = self.inspection_point(id) {
                self.focus_point(pos);
                return;
            }
            self.gestures.following = None;
        }
        let cursor = self.cursor.unwrap_or_else(|| self.field_rect().center());
        let roster = !self.airwing && hud::over_roster(self, cursor) && self.can_order();
        // Stop any residual zoom as soon as the player commits to a click.
        if pointing || grabbing {
            self.gestures.zoom = None;
            self.gestures.roster_lines = 0.;
        } else if roster && wheel != 0. {
            self.gestures.zoom = None;
            // Pixel wheels can emit many small updates per turn of a page.
            let lines = &mut self.gestures.roster_lines;
            if *lines * wheel < 0. {
                *lines = 0.;
            }
            *lines += wheel;
            if lines.abs() >= 1. {
                *lines = lines.fract();
                self.perform(Action::Page(if wheel < 0. { 1 } else { -1 }));
            }
        } else {
            if !roster {
                self.gestures.roster_lines = 0.;
            }
            self.wheel_zoom(cursor, wheel, dt);
        }
        if grabbing {
            let delta = c.motion.delta / c.scale.0;
            if self.held(Hotkey::Drag, &c.keys) {
                self.pan_pixels(-delta);
            } else if delta.x != 0. {
                let center = self.ground(self.field_rect().center());
                let width = self.metres_per_pixel() * self.field_rect().width();
                self.yaw = (self.yaw + delta.x * 0.008).rem_euclid(std::f32::consts::TAU);
                self.zoom = self.zoom_for_width(width);
                self.focus_point(center);
            }
            self.clamp_focus();
            return;
        }
        use Hotkey as H;
        let pan = |main, alt| f32::from(self.held(main, &c.keys) || self.held(alt, &c.keys));
        let mut dir = vec2(
            pan(H::Right, H::RightAlt) - pan(H::Left, H::LeftAlt),
            pan(H::Down, H::DownAlt) - pan(H::Up, H::UpAlt),
        )
        .normalize_or_zero();
        if dir == Vec2::ZERO && self.cursor.is_some() && !pointing && self.gestures.zoom.is_none() {
            dir = camera::edge_direction(cursor, self.size) * self.settings.edge as f32 / 50.;
        }
        // Keyboard and edge scrolling have the same speed in screen space
        // at every zoom. Limit jumps after a long frame or a window switch.
        let speed = self.field_rect().size().min_element() * 0.68;
        self.pan_pixels(dir * speed * dt.min(0.05));
        self.clamp_focus();
    }
}

#[derive(SystemParam)]
pub(super) struct Controls<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scale: Res<'w, UiScale>,
}
pub(super) fn input(
    mut g: ResMut<Game>,
    c: Controls,
    time: Res<Time>,
    mut clipboard: ResMut<Clipboard>,
    mut exit: MessageWriter<AppExit>,
) {
    let shift = g.held(Hotkey::Queue, &c.keys);
    g.gestures.now = time.elapsed_secs_f64();
    if g.room == Room::Editor {
        if g.settings.reduced_flashes {
            g.armoury.muster.settle();
        } else {
            g.armoury.muster.advance(time.delta_secs());
        }
        hud::armoury::preview_transport(&mut g);
    }
    g.camera(&c, time.delta_secs());
    let action = g.keyboard_action(&c.keys);
    // A button edge lasts one update. Finish picking against the current
    // camera before independent time/view shortcuts can change it. Screen
    // transitions, cancellation and competing orders retain priority.
    let action = match action {
        Some(key @ (Action::Pause | Action::Inspect | Action::ResetView | Action::Seek(_))) => {
            let pointer = g.pointer(&c.buttons, shift);
            if pointer != Some(key) {
                if key == Action::Inspect {
                    // Tab also inspects when there are no subgroups to cycle.
                    let binding = if g.held(Hotkey::Inspect, &c.keys) {
                        Hotkey::Inspect
                    } else {
                        Hotkey::Cycle
                    };
                    g.gestures.following = g.inspect().map(|id| (id, InspectHold::Key(binding)));
                } else {
                    g.perform(key);
                }
            }
            pointer
        }
        Some(exclusive) => Some(exclusive),
        None => g.pointer(&c.buttons, shift),
    };
    if let Some(a) = action {
        match a {
            Action::Inspect => {
                g.gestures.following = g.inspect().map(|id| (id, InspectHold::Button));
            }
            Action::Armoury(edit) => {
                let now = g.gestures.now;
                // Keep the replacement target when browsing another unit
                // that's already in the draft.
                let edit = match edit {
                    Edit::Choice(i)
                        if c.keys
                            .any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) =>
                    {
                        Edit::Candidate(i)
                    }
                    _ => edit,
                };
                let edit = g.armoury.click(edit, now);
                g.armoury.edit(edit, &mut clipboard);
            }
            Action::Update if g.room == Room::Home => {
                if g.updater.click() {
                    exit.write(AppExit::Success);
                }
            }
            Action::CancelUpdate => g.updater.cancel(),
            Action::Exit => {
                exit.write(AppExit::Success);
            }
            Action::Copy(id) => {
                if let Some((_, code)) = g.view.invites.iter().find(|(n, _)| *n == id).cloned() {
                    g.message(if clipboard.set_text(code).is_ok() {
                        "Invite copied. Share it privately."
                    } else {
                        "Clipboard unavailable."
                    });
                }
            }
            Action::Join => match clipboard.fetch_text().poll_result() {
                Some(Ok(code)) if code.trim().starts_with("SS3.") && code.len() <= 1024 => {
                    g.launch(Room::Guest);
                    g.session = Some(Session::join(code.trim().to_string()));
                }
                _ => g.message("Copy a new SS3 invite before joining."),
            },
            _ => g.perform(a),
        }
    }
    // Resolve the pointer once for both the terrain ring and its HUD readout.
    g.gestures.artillery = g.artillery_preview();
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;
    use bevy::ecs::system::SystemState;

    fn frame(game: &mut Game, pressed: &[KeyCode]) -> Option<Action> {
        let mut world = World::new();
        let mut keys = ButtonInput::default();
        for &code in pressed {
            keys.press(code);
        }
        world.insert_resource(keys);
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<AccumulatedMouseScroll>();
        world.init_resource::<AccumulatedMouseMotion>();
        world.init_resource::<UiScale>();
        let mut state = SystemState::<Controls>::new(&mut world);
        let controls = state.get(&world).unwrap();
        game.camera(&controls, 0.1);
        game.keyboard(&controls.keys)
    }

    #[test]
    fn manual_group_recall_cancels_purchase_selection() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let first = g.selected[0];
        g.groups[3] = vec![first];
        g.selecting = Some(g.state().next_id);
        frame(&mut g, &[Digit3]);
        assert_eq!(g.selected, [first]);
        assert_eq!(g.selecting, None);
    }

    #[test]
    fn wasd_pans_even_with_a_unit_selected() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::Vote);
        // Include dismounted infantry so the Dig In shortcut is legal.
        g.perform(Action::Command(Command::Unload));
        g.perform(Action::All);
        assert!(!g.selected.is_empty());
        for (letter, direction) in [
            (KeyS, Vec2::Y),
            (KeyW, -Vec2::Y),
            (KeyA, -Vec2::X),
            (KeyD, Vec2::X),
        ] {
            g.focus = Vec2::ZERO;
            assert!(
                frame(&mut g, &[letter]).is_none(),
                "accidental order on {letter:?}"
            );
            assert!(g.focus.normalize_or_zero().dot(direction) > 0.999);
        }
        for (key, action) in [
            (KeyM, Action::Mode(Mode::Move)),
            (Space, Action::Command(Command::Stop)),
            (KeyY, Action::Command(Command::DigIn)),
            (KeyF, Action::Mode(Mode::Fast)),
            (KeyR, Action::Mode(Mode::Reverse)),
        ] {
            let focus = g.focus;
            assert!(frame(&mut g, &[key]) == Some(action), "{key:?}");
            assert_eq!(g.focus, focus);
        }
    }

    #[test]
    fn guest_and_local_camera_keys_keep_panning_during_selection_and_after_ready() {
        for seat in 0..2 {
            let mut s = State::default();
            assert!(s.apply(seat, Order::Starter));
            let mut g = Game {
                room: if seat == 1 {
                    Room::Guest
                } else {
                    Room::Practice
                },
                ..Default::default()
            };
            g.view.connected = true;
            g.view.state = s.for_seat(seat);
            g.zoom = g.zoom_for_width(7_111.);
            assert!(frame(&mut g, &[KeyA]).is_none());
            assert!(g.focus.x < 0.);
            g.perform(Action::All);
            assert!(!g.selected.is_empty());
            let before = g.focus;
            assert!(frame(&mut g, &[KeyA]).is_none());
            let panned = g.focus;
            assert!(panned.x < before.x);
            assert!(frame(&mut g, &[KeyM]) == Some(Action::Mode(Mode::Move)));
            assert_eq!(g.focus, panned);
            assert!(s.apply(seat, Order::Ready));
            g.view.state = s.for_seat(seat);
            assert!(!g.can_order());
            assert!(frame(&mut g, &[KeyD]).is_none());
            assert!(g.focus.x > panned.x, "seat {seat} cannot pan after Ready");
        }
    }

    #[test]
    fn releasing_ctrl_before_a_does_not_turn_select_all_into_an_order() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::Clear);
        let mut keys = ButtonInput::default();
        keys.press(ControlLeft);
        keys.press(KeyA);
        let action = g.keyboard(&keys).unwrap();
        assert!(action == Action::All);
        g.perform(action);
        keys.clear();
        keys.release(ControlLeft);
        assert!(g.keyboard(&keys).is_none());
        assert!(g.mode == Mode::Move);
    }

    #[test]
    fn wasd_pans_without_giving_orders() {
        let mut game = Game::default();
        game.launch(Room::Practice);
        game.perform(Action::Starter);
        game.perform(Action::Clear);
        for width in [16000., 480.] {
            assert!(game.selected.is_empty());
            game.zoom = game.zoom_for_width(width);
            for (key, dir) in [
                (KeyW, -Vec2::Y),
                (KeyA, -Vec2::X),
                (KeyS, Vec2::Y),
                (KeyD, Vec2::X),
            ] {
                game.focus = Vec2::ZERO;
                assert!(frame(&mut game, &[key]).is_none());
                assert!(
                    game.focus.normalize_or_zero().dot(dir) > 0.999,
                    "{key:?} at {width} m"
                );
            }
            if game.state().phase == Phase::Lobby {
                game.perform(Action::Vote);
            }
        }
    }

    #[test]
    fn camera_pan_keeps_the_pending_reverse_armed() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        assert!(!g.selected.is_empty());
        g.focus = Vec2::ZERO;
        let mut keys = ButtonInput::default();
        keys.press(KeyR);
        assert!(g.keyboard_action(&keys).is_none());
        assert!(frame(&mut g, &[KeyW, KeyD]).is_none());
        assert!(g.focus.x > 0. && g.focus.y < 0.);
        assert!(g.mode == Mode::Reverse);
        assert!(frame(&mut g, &[ShiftLeft, KeyS]).is_none());
        assert!(g.focus.y > 0.);
        assert!(g.mode == Mode::Reverse);
    }

    #[test]
    fn camera_keys_preserve_selection_shortcuts_menus_and_replay_seeking() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::Vote);
        g.focus = Vec2::ZERO;
        for (keys, action) in [
            (&[ControlLeft, KeyA][..], Action::All),
            (&[ControlRight, KeyA], Action::All),
        ] {
            assert!(frame(&mut g, keys) == Some(action));
            assert_eq!(g.focus, Vec2::ZERO);
        }
        g.perform(Action::Clear);
        g.guide = Some(2);
        assert!(frame(&mut g, &[KeyW]).is_none());
        assert_eq!(g.focus, Vec2::ZERO);
        g.guide = None;
        g.history.cursor = Some(0);
        assert!(frame(&mut g, &[ArrowLeft]) == Some(Action::Seek(-10)));
        assert_eq!(g.focus, Vec2::ZERO);
        assert!(frame(&mut g, &[KeyD]).is_none());
        let distance = (g.focus * vec2(1., 0.8)).length();
        assert!(g.focus.x > 0.);
        g.focus = Vec2::ZERO;
        assert!(frame(&mut g, &[KeyD, KeyW, ArrowUp]).is_none());
        assert!(g.focus.x > 0. && g.focus.y < 0.);
        assert!(((g.focus * vec2(1., 0.8)).length() - distance).abs() < 0.0001);
    }
}

#[cfg(test)]
mod parity;

#[cfg(test)]
mod camera_tests;

#[cfg(test)]
mod ui_tests;

#[cfg(test)]
mod hotkey_tests;
