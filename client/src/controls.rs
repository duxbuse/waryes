use super::*;
use bevy::{
    clipboard::Clipboard,
    ecs::system::SystemParam,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
};

mod pointer;

#[derive(Default)]
pub(super) struct Gestures {
    now: f64,
    group: Option<(usize, f64)>,
    click: Option<(u32, f64)>,
    cycle: Vec<Vec<u32>>,
    held: Option<Mode>,
    stroke: Option<pointer::Stroke>,
}

impl Game {
    pub(super) fn max_zoom(&self) -> f32 {
        self.zoom_for_width(240.)
    }
    pub(super) fn waypoint(&self, p: Vec2) -> Option<u32> {
        self.state()
            .units
            .iter()
            // A click on the roof selects the building's entire garrison.
            // Individual occupants remain selectable through their IN tags.
            .filter(|u| u.alive() && u.mounted.is_none() && u.building.is_none())
            .map(|u| {
                let pos = self.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
                (u.id, field::unit_anchor(self, u, pos.into()).distance(p))
            })
            .filter(|&(_, dist)| dist < 19.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }
    pub(super) fn wasd_orders(&self) -> bool {
        !self.selected.is_empty() && self.can_order()
    }

    pub(super) fn placing(&self) -> bool {
        self.buying.is_some() || !self.pending_group.is_empty()
    }

    fn cycle_type(&mut self) -> bool {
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
        cycle.rotate_left(1);
        self.clear_task();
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

    /// Keep menu, guide and diagnostics on F1–3. Shift accesses those card
    /// slots, and also works on F4–12. Ctrl skips empty categories.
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

    fn keyboard(&mut self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use KeyCode::*;
        let key = |k| keys.just_pressed(k);
        let ctrl = keys.pressed(ControlLeft) || keys.pressed(ControlRight);
        let shift = keys.any_pressed([ShiftLeft, ShiftRight]);
        let help = shift && key(Slash);
        if self.can_order()
            && let Some(slot) = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12]
                .iter()
                .position(|&k| key(k))
            && (ctrl || shift || slot >= 3)
        {
            return self.deck_key(slot, ctrl);
        }
        if key(F3) {
            self.diagnostics = if self.diagnostics.is_some() {
                None
            } else {
                Some(String::new())
            };
            return None;
        }
        if self.guide.is_some() {
            return (key(Escape) || key(F2) || key(Enter) || help).then_some(Action::Guide(None));
        }
        if help && self.field_open() && !self.options && !self.confirm {
            return Some(Action::Guide(Some(2)));
        }
        if !self.options && self.room != Room::Editor && key(F2) {
            return Some(Action::Guide(Some(0)));
        }
        if self.options {
            return (key(Escape) || key(Enter)).then_some(Action::Settings);
        }
        if self.room == Room::Editor && self.armoury.input(keys) {
            return None;
        }
        if key(Escape) {
            return Some(if self.confirm {
                Action::Resume
            } else if self.history.cursor.is_some() {
                Action::EndReplay
            } else if self.buying.is_some()
                || self.mode != Mode::Move
                || !self.pending_group.is_empty()
            {
                self.clear_task();
                return None;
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
            return (key(F1) || key(Enter)).then_some(Action::Resume);
        }
        if !self.in_match() {
            if key(KeyV) && ctrl && self.room != Room::Editor {
                return Some(Action::Join);
            }
            if key(Enter) {
                return match self.room {
                    Room::Home => Some(Action::Setup),
                    Room::Setup => Some(Action::Launch(if self.with_friends() {
                        Room::Online
                    } else {
                        Room::Practice
                    })),
                    _ => None,
                };
            }
            return None;
        }
        if key(F1) && self.field_open() {
            return Some(Action::Menu);
        }
        if self.field_open() {
            if key(Home) {
                return Some(Action::ResetView);
            }
            if key(Tab) {
                if !shift && self.can_order() && self.cycle_type() {
                    return None;
                }
                return Some(Action::Inspect);
            }
        }
        if self.history.cursor.is_some() {
            return if key(Space) {
                Some(Action::Pause)
            } else if key(ArrowLeft) {
                Some(Action::Seek(-10))
            } else if key(ArrowRight) {
                Some(Action::Seek(10))
            } else {
                None
            };
        }
        if key(Enter) && self.view.connected && self.state().phase != Phase::Playing {
            return Some(Action::Vote);
        }
        if key(Space)
            && (self.room == Room::Practice || self.history.cursor.is_some())
            && self.state().phase == Phase::Playing
        {
            return Some(Action::Pause);
        }
        if !self.can_order() {
            if self.gestures.held.take() == Some(self.mode) {
                self.mode = Mode::Move;
            }
            return None;
        }
        for (n, k) in [
            Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ]
        .into_iter()
        .enumerate()
        {
            if key(k) {
                if ctrl {
                    self.groups[n] = self.selected.clone();
                } else {
                    self.recall(n);
                }
                return None;
            }
        }
        let hold = self
            .selected
            .iter()
            .filter_map(|&id| self.unit(id))
            .all(|u| u.return_fire);
        if key(KeyA) && ctrl {
            return Some(Action::All);
        }
        if key(KeyP) && self.state().phase == Phase::Lobby {
            return Some(Action::Starter);
        }
        if (self.state().phase == Phase::Lobby && (key(KeyL) || key(Delete)))
            || (self.state().phase == Phase::Playing && key(KeyX))
        {
            return Some(Action::Command(Command::Sell));
        }
        if key(KeyZ) && !self.selected.is_empty() {
            self.issue_split(
                |u| u.return_fire,
                Command::ReturnFire(false),
                Command::ReturnFire(true),
            );
            return None;
        }
        // Keep a held modifier until key-up even after an order consumes the mode.
        let travel = self.wasd_orders() || self.state().phase == Phase::Playing && self.placing();
        // Only continue a modifier that began as an order. Releasing Ctrl
        // first after Select All, or finishing a pan, must not start attack.
        let modifier = |k, mode| key(k) || self.gestures.held == Some(mode) && keys.pressed(k);
        let held = if self.wasd_orders() && !ctrl && modifier(KeyA, Mode::Attack) {
            Some(Mode::Attack)
        } else if travel && modifier(KeyR, Mode::Reverse) {
            Some(Mode::Reverse)
        } else if travel && modifier(KeyF, Mode::Fast) {
            Some(Mode::Fast)
        } else {
            None
        };
        if self.gestures.held.take() == Some(self.mode) && held.is_none() {
            self.mode = Mode::Move;
        }
        self.gestures.held = held;
        if let Some(mode) = held
            && self.mode != mode
        {
            return Some(Action::Mode(mode));
        }
        if self.wasd_orders() {
            if key(KeyW) && self.state().phase == Phase::Playing {
                return Some(Action::Plan);
            }
            if key(KeyS) {
                return Some(Action::Command(Command::Stop));
            }
            if key(KeyD) {
                return Some(Action::Command(Command::DigIn));
            }
        }
        [
            (KeyM, Action::Mode(Mode::Move)),
            (KeyE, Action::Command(Command::Unload)),
            (KeyG, Action::Mode(Mode::Garrison)),
            (KeyU, Action::Command(Command::Ungarrison)),
            (KeyH, Action::Command(Command::ReturnFire(!hold))),
        ]
        .into_iter()
        .find(|(k, _)| key(*k))
        .map(|(_, a)| a)
    }
    fn camera(&mut self, c: &Controls, dt: f32) {
        if !self.field_open() || self.confirm || self.options || self.guide.is_some() {
            return;
        }
        let cursor = self.cursor.unwrap_or(self.size * 0.5);
        let wheel = c.scroll.delta.y.clamp(-4., 4.);
        if hud::roster_area(self).contains(cursor) && self.can_order() {
            if wheel != 0. {
                self.perform(Action::Page(if wheel < 0. { 1 } else { -1 }));
            }
        } else if wheel != 0. {
            let offset = (cursor - self.field_rect().center()) * vec2(1., 1.25) / self.size.x;
            let anchor = self.focus + offset * self.span();
            self.perform(Action::Zoom(
                (wheel * self.settings.scroll as f32 * 0.0026).exp(),
            ));
            self.focus = anchor - offset * self.span();
        }
        use KeyCode::*;
        // Replay owns the horizontal arrows for seeking. Ctrl+A selects
        // the army, so leave the camera still during that chord.
        let keys = &c.keys;
        let letters = !self.wasd_orders() && !keys.any_pressed([ControlLeft, ControlRight]);
        let pan = |arrow, letter| {
            f32::from(
                (keys.pressed(arrow)
                    && (self.history.cursor.is_none() || !matches!(arrow, ArrowRight | ArrowLeft)))
                    || (letters && keys.pressed(letter)),
            )
        };
        let mut dir = vec2(
            pan(ArrowRight, KeyD) - pan(ArrowLeft, KeyA),
            pan(ArrowDown, KeyS) - pan(ArrowUp, KeyW),
        )
        .normalize_or_zero();
        if dir == Vec2::ZERO
            && self.cursor.is_some()
            && self.drag.is_none()
            && self.gestures.stroke.is_none()
        {
            let edge = |x: f32, w: f32| {
                if x < 5. {
                    -1.
                } else if x > w - 5. {
                    1.
                } else {
                    0.
                }
            };
            dir += vec2(edge(cursor.x, self.size.x), edge(cursor.y, self.size.y))
                * self.settings.edge as f32
                / 50.;
        }
        self.focus += dir * dt * 56. / self.zoom;
        if c.buttons.pressed(MouseButton::Middle) {
            self.focus -= c.motion.delta * vec2(1., 1.25) * self.span() / self.size.x / c.scale.0;
        }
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
    let shift = c.keys.pressed(KeyCode::ShiftLeft) || c.keys.pressed(KeyCode::ShiftRight);
    g.gestures.now = time.elapsed_secs_f64();
    g.camera(&c, time.delta_secs());
    let mut action = g.keyboard(&c.keys);
    // A modifier and the mouse can arrive in the same frame.
    if let Some(Action::Mode(mode)) = action {
        if g.gestures.held == Some(mode) {
            // Changing a travel modifier mid-stroke keeps the drawn path.
            g.mode = mode;
        } else {
            g.perform(Action::Mode(mode));
        }
        action = None;
    }
    let Some(a) = action.or_else(|| g.pointer(&c.buttons, shift)) else {
        return;
    };
    match a {
        Action::Armoury(edit) => g.armoury.edit(edit, &mut clipboard),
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
    fn guest_and_local_camera_keys_yield_only_to_available_orders() {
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
            g.zoom = g.zoom_for_width(16_000.);
            assert!(frame(&mut g, &[KeyA]).is_none());
            assert!(g.focus.x < 0.);
            g.perform(Action::All);
            assert!(!g.selected.is_empty());
            let panned = g.focus;
            assert!(frame(&mut g, &[KeyA]) == Some(Action::Mode(Mode::Attack)));
            assert_eq!(g.focus, panned);
            assert!(s.apply(seat, Order::Ready));
            g.view.state = s.for_seat(seat);
            assert!(!g.can_order());
            assert!(frame(&mut g, &[KeyD]).is_none());
            assert!(g.focus.x > panned.x, "seat {seat} cannot pan after Ready");
        }
    }

    #[test]
    fn releasing_ctrl_before_a_does_not_turn_select_all_into_attack_move() {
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
    fn wasd_keeps_the_original_orders_only_while_selected() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        assert!(!g.selected.is_empty());
        g.focus = Vec2::ZERO;
        assert!(frame(&mut g, &[KeyW]).is_none());
        assert_eq!(g.focus, Vec2::ZERO);
        g.perform(Action::Vote);
        for (key, action) in [
            (KeyW, Action::Plan),
            (KeyA, Action::Mode(Mode::Attack)),
            (KeyS, Action::Command(Command::Stop)),
            (KeyD, Action::Command(Command::DigIn)),
        ] {
            assert!(frame(&mut g, &[key]) == Some(action));
            assert_eq!(g.focus, Vec2::ZERO);
        }
        assert!(frame(&mut g, &[ArrowLeft]).is_none());
        assert!(g.focus.x < 0.);
        g.perform(Action::Clear);
        assert!(frame(&mut g, &[KeyD]).is_none());
        assert!(g.focus.x.abs() < 1e-4);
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
        let distance = g.focus.length();
        assert!(g.focus.x > 0.);
        g.focus = Vec2::ZERO;
        assert!(frame(&mut g, &[KeyD, KeyW, ArrowUp]).is_none());
        assert!(g.focus.x > 0. && g.focus.y < 0.);
        assert!((g.focus.length() - distance).abs() < 0.0001);
    }
}

#[cfg(test)]
mod parity;
