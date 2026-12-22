use super::*;
use KeyCode::*;

fn opening() -> Game {
    let mut game = Game::default();
    game.launch(Room::Practice);
    game.perform(Action::Starter);
    game
}

fn tap(g: &mut Game, keys: &[KeyCode]) {
    let mut input = ButtonInput::default();
    for key in keys {
        input.press(*key);
    }
    if let Some(action) = g.keyboard_action(&input) {
        g.perform(action);
    }
}

fn click(g: &mut Game, p: Vec2, button: MouseButton, shift: bool) {
    let mut input = ButtonInput::default();
    g.cursor = Some(p);
    input.press(button);
    if let Some(action) = g.pointer(&input, shift) {
        g.perform(action);
    }
    input.clear();
    input.release(button);
    if let Some(action) = g.pointer(&input, shift) {
        g.perform(action);
    }
}

#[test]
fn right_click_cancels_a_card_instead_of_spending_credits() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Card(0));
    let p = g.field_rect().center();
    click(&mut g, p, MouseButton::Right, false);
    assert!(g.buying.is_none() && g.state().units.is_empty());
}

#[test]
fn right_drag_waits_for_release_then_spreads_along_a_bend() {
    let mut g = opening();
    g.selected.truncate(3);
    let mut input = ButtonInput::default();
    let center = g.field_rect().center();
    let points = [center - Vec2::X * 90., center, center + Vec2::Y * 72.];
    input.press(MouseButton::Right);
    g.cursor = Some(points[0]);
    g.pointer(&input, false);
    assert!(
        g.selected
            .iter()
            .all(|&id| g.unit(id).unwrap().orders.is_empty())
    );
    input.clear();
    g.cursor = Some(points[1]);
    g.pointer(&input, false);
    input.release(MouseButton::Right);
    g.cursor = Some(points[2]);
    g.pointer(&input, false);
    assert!(g.notice.contains("Formation"), "{}", g.notice);
    // The simulation assigns flanks by approach direction, independently
    // of the order in which starter units were selected.
    let mut available = points.to_vec();
    for &id in &g.selected {
        let [Command::Move(dest)] = g.unit(id).unwrap().orders.as_slice() else {
            panic!("expected move");
        };
        let target = g.project(*dest);
        let slot = available
            .iter()
            .position(|p| p.distance(target) < 5.)
            .unwrap_or_else(|| panic!("unexpected slot {target:?} for unit {id}"));
        available.swap_remove(slot);
    }
    assert!(available.is_empty());
}

#[test]
fn deck_shortcuts_stay_clear_of_menu_help_and_diagnostics() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    tap(&mut g, &[ControlLeft, F1]);
    assert!(g.category > 0 && !g.confirm);
    tap(&mut g, &[ShiftLeft, F1]);
    assert_eq!(g.buying, Some(g.cards()[0]));
    tap(&mut g, &[Escape]);
    tap(&mut g, &[F2]);
    assert_eq!(g.guide, Some(0));
    tap(&mut g, &[F2]);
    tap(&mut g, &[F3]);
    assert!(g.diagnostics.is_some());
    tap(&mut g, &[F1]);
    assert!(g.confirm);
}

#[test]
fn double_tapping_a_group_centres_the_selection() {
    let mut g = opening();
    g.selected.truncate(1);
    tap(&mut g, &[ControlLeft, Digit3]);
    let expected = g.selected.clone();
    g.perform(Action::Clear);
    g.perform(Action::ResetView);
    tap(&mut g, &[Digit3]);
    assert_eq!(g.selected, expected);
    assert_eq!(g.zoom, 1.);
    g.gestures.now += 0.2;
    tap(&mut g, &[Digit3]);
    assert!(g.zoom > 1. && g.focus.x < 0.);
}

#[test]
fn double_click_selects_all_owned_of_one_kind() {
    let mut g = opening();
    let first = g
        .state()
        .units
        .iter()
        .find(|u| {
            u.mounted.is_none()
                && g.state()
                    .units
                    .iter()
                    .any(|v| v.id != u.id && v.kind == u.kind && v.mounted.is_none())
        })
        .unwrap();
    let (id, kind, pos) = (first.id, first.kind, first.pos);
    g.perform(Action::Select(id));
    g.perform(Action::Inspect);
    let screen = field::unit_anchor(&g, g.unit(id).unwrap(), pos);
    for _ in 0..2 {
        click(&mut g, screen, MouseButton::Left, false);
    }
    let expected = g
        .state()
        .units
        .iter()
        .filter(|u| u.mounted.is_none() && u.kind == kind)
        .map(|u| u.id)
        .collect::<Vec<_>>();
    assert!(expected.len() > 1);
    assert_eq!(g.selected, expected);
    click(&mut g, screen, MouseButton::Left, true);
    assert!(!g.selected.contains(&id));
}

#[test]
fn shift_adds_one_order_and_movement_modifiers_end_on_release() {
    let mut g = opening();
    g.selected.truncate(1);
    let id = g.selected[0];
    let p = g.field_rect().center();
    for (key, movement) in [
        (KeyF, Mode::Fast),
        (KeyT, Mode::Attack),
        (KeyR, Mode::Reverse),
    ] {
        tap(&mut g, &[key]);
        assert!(g.mode == movement);
        click(&mut g, p, MouseButton::Right, false);
        assert!(g.notice.contains("destination"), "{}", g.notice);
        tap(&mut g, &[key]);
        click(&mut g, p + Vec2::X * 110., MouseButton::Right, true);
        assert!(g.notice.contains("Queued"), "{}", g.notice);
        let orders = &g.unit(id).unwrap().orders;
        assert_eq!(orders.len(), 2);
        assert!(orders.iter().all(|cmd| matches!(
            (cmd, movement),
            (Command::Fast(_), Mode::Fast)
                | (Command::AttackMove(_), Mode::Attack)
                | (Command::Reverse(_), Mode::Reverse)
        )));
        tap(&mut g, &[]);
        assert!(g.mode == Mode::Move);
    }
}

#[test]
fn setup_refund_is_locked_in_battle() {
    let mut g = opening();
    let id = g.selected[0];
    g.perform(Action::Select(id));
    tap(&mut g, &[KeyL]);
    assert!(g.unit(id).is_none());
    g.perform(Action::All);
    g.perform(Action::Vote);
    let remaining = g.selected.clone();
    tap(&mut g, &[Delete]);
    assert!(!remaining.is_empty() && remaining == g.selected);
}

#[test]
fn attack_modifier_distinguishes_a_building_from_ground() {
    let mut g = opening();
    g.perform(Action::Vote);
    tap(&mut g, &[KeyT]);
    let p = g.map().buildings[0].pos;
    g.target(p, false, None);
    assert!(
        g.selected
            .iter()
            .any(|&id| g.unit(id).unwrap().orders == [Command::AttackBuilding(0)])
    );
}

#[test]
fn q_can_exit_a_building_and_unload_a_carrier_together() {
    let mut g = opening();
    g.perform(Action::Vote);
    let mut carriers = g.state().units.iter().filter_map(|u| u.mounted);
    let carrier = carriers.next().unwrap();
    let second = carriers.next().unwrap();
    let sim = g.sim.as_mut().unwrap();
    let pos = sim.map().buildings[0].pos;
    let squad = sim
        .units
        .iter_mut()
        .find(|u| u.mounted == Some(second))
        .unwrap();
    squad.mounted = None;
    squad.pos = pos;
    squad.building = Some(0);
    let id = squad.id;
    g.sync();
    // A single Q press covers an occupant, a loaded carrier and an
    // empty carrier. Count both kinds of success in the same receipt.
    g.selected = vec![id, carrier, second];
    tap(&mut g, &[KeyQ]);
    assert_eq!(g.unit(id).unwrap().orders, [Command::Ungarrison]);
    assert!(!g.state().units.iter().any(|u| u.mounted == Some(carrier)));
    assert!(g.notice.contains("2 of 3 units"), "{}", g.notice);
}

#[test]
fn z_switches_fire_policy_and_question_mark_opens_controls() {
    let mut g = opening();
    tap(&mut g, &[KeyZ]);
    assert!(g.selected.iter().all(|&i| g.unit(i).unwrap().return_fire));
    tap(&mut g, &[ShiftLeft, Slash]);
    assert_eq!(g.guide, Some(2));
    tap(&mut g, &[ShiftRight, Slash]);
    assert_eq!(g.guide, None);
}

#[test]
fn mixed_tab_cycles_through_only_the_original_units() {
    let mut g = opening();
    let all = g.selected.clone();
    let kinds = all
        .iter()
        .map(|&id| g.unit(id).unwrap().kind)
        .collect::<HashSet<_>>();
    assert!(kinds.len() > 1);
    let mut cycled = Vec::<u32>::new();
    for _ in 0..kinds.len() {
        tap(&mut g, &[Tab]);
        let kind = g.unit(g.selected[0]).unwrap().kind;
        assert!(
            g.selected
                .iter()
                .all(|&id| g.unit(id).unwrap().kind == kind)
        );
        cycled.extend(&g.selected);
    }
    cycled.sort();
    assert_eq!(cycled, all);
}

#[test]
fn escape_clears_an_empty_building_selection_before_opening_the_menu() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    let pos = g.map().buildings[0].pos;
    g.perform(Action::Focus(pos));
    g.zoom = g.zoom_for_width(300.);
    let p = g.project(pos);
    click(&mut g, p, MouseButton::Left, false);
    g.cursor = None;
    g.sync();
    assert_eq!(g.selected_building, Some(0));
    assert_eq!(g.eligible_count(Action::Clear), 1);
    tap(&mut g, &[Escape]);
    assert_eq!(g.selected_building, None);
    assert!(!g.confirm);
    tap(&mut g, &[Escape]);
    assert!(g.confirm);
}

#[test]
fn selecting_a_building_selects_all_its_occupants() {
    let mut g = opening();
    g.perform(Action::Vote);
    let pos = g.map().buildings[0].pos;
    let sim = g.sim.as_mut().unwrap();
    let mut expected = Vec::new();
    for unit in sim
        .units
        .iter_mut()
        .filter(|u| u.owner == 0 && u.mounted.is_some())
        .take(2)
    {
        unit.mounted = None;
        unit.pos = pos;
        unit.building = Some(0);
        expected.push(unit.id);
    }
    assert_eq!(expected.len(), 2);
    g.sync();
    g.perform(Action::Focus(pos));
    g.zoom = g.zoom_for_width(800.);
    let p = g.project(pos);
    click(&mut g, p, MouseButton::Left, false);
    assert_eq!(g.selected, expected);
    click(&mut g, p, MouseButton::Left, true);
    assert!(g.selected.is_empty());
}

#[test]
fn queued_drag_adds_one_waypoint_even_if_shift_is_released_first() {
    for shift_held in [true, false] {
        let mut g = opening();
        g.selected.truncate(3);
        let center = g.field_rect().center();
        click(&mut g, center, MouseButton::Right, false);
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Right);
        g.cursor = Some(center + Vec2::Y * 70.);
        g.pointer(&mouse, true);
        mouse.clear();
        let target = center - Vec2::Y * 80.;
        g.cursor = Some(target);
        g.pointer(&mouse, shift_held);
        assert!(g.formation_preview().is_empty());
        assert_eq!(g.order_preview(), Some((target, true)));
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, shift_held);
        for &id in &g.selected {
            assert_eq!(
                g.unit(id).unwrap().orders.len(),
                2,
                "Shift held: {shift_held}"
            );
        }
    }
}

#[test]
fn airwing_locates_evacuates_and_calls_the_same_plane_back_for_free() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].category == "AIR")
        .unwrap();
    g.perform(Action::Card(card));
    assert!(g.airwing && g.state().units.is_empty());
    g.perform(Action::Vote);
    g.launch_test_plane();
    let id = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == 0 && u.plane())
        .unwrap()
        .id;
    let stock = g.available(card);
    let button = |g: &Game, action| {
        hud::layout(g)
            .into_iter()
            .find(|i| i.action == Some(action))
            .unwrap()
            .rect
            .center()
    };
    tap(&mut g, &[KeyO]);
    assert!(g.airwing);
    let p = button(&g, Action::TrackPlane(id));
    click(&mut g, p, MouseButton::Left, false);
    assert!(!g.airwing);
    assert_eq!(g.selected, [id]);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.action == Some(Action::Command(Command::Evacuate)))
    );
    tap(&mut g, &[KeyV]);
    let s = g.sim.as_mut().unwrap();
    let edge = -s.map().size * 0.5;
    let plane = s.units.iter_mut().find(|u| u.id == id).unwrap();
    assert!(plane.evacuating());
    plane.pos[0] = edge + 1.;
    plane.heading = std::f32::consts::PI;
    s.step();
    g.sync();
    let p = button(&g, Action::Airwing);
    click(&mut g, p, MouseButton::Left, false);
    assert!(g.airwing);
    assert!(
        hud::layout(&g)
            .iter()
            .all(|i| i.action.is_none_or(|a| a == Action::Airwing))
    );
    let s = g.sim.as_mut().unwrap();
    for _ in 0..HZ {
        s.step();
    }
    s.credits[0] = 0;
    g.sync();
    let p = button(&g, Action::Relaunch(id));
    click(&mut g, p, MouseButton::Left, false);
    assert_eq!(g.relaunch, Some(id));
    assert!(g.buying.is_none());
    let dest = g.field_rect().center();
    click(&mut g, dest, MouseButton::Left, false);
    g.sync();
    assert!(!g.placing());
    assert_eq!(g.available(card), stock);
    assert!(g.state().hangar.is_empty());
    assert_eq!(g.state().deliveries[0].crew.unwrap().slot, 0);
    assert_eq!(g.state().credits[0], 0);
}

#[test]
fn responsive_selection_locks_onto_a_moving_unit_on_press() {
    let mut g = opening();
    let id = g.selected[0];
    g.perform(Action::Select(id));
    g.perform(Action::Inspect);
    let u = g.unit(id).unwrap();
    g.cursor = Some(field::unit_anchor(&g, u, u.pos));
    g.perform(Action::Clear);
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Left);
    g.pointer(&mouse, false);
    assert_eq!(g.selected, [id], "press should select before release");
    g.displayed.insert(id, Vec2::ZERO);
    mouse.clear();
    mouse.release(MouseButton::Left);
    g.pointer(&mouse, false);
    assert_eq!(g.selected, [id], "release must not repick");
}

#[test]
fn responsive_mixed_selection_can_isolate_commander_from_the_panel() {
    let mut g = opening();
    let target = hud::layout(&g)
        .into_iter()
        .find(|item| {
            matches!(item.action, Some(Action::Select(_))) && hud::panel_at(&g, item.rect.center())
        })
        .unwrap();
    let Some(Action::Select(id)) = target.action else {
        unreachable!()
    };
    click(&mut g, target.rect.center(), MouseButton::Left, false);
    assert_eq!(g.selected, [id]);
}

#[test]
fn responsive_releasing_fast_before_mouse_up_keeps_the_order() {
    let mut g = opening();
    g.selected.truncate(1);
    let id = g.selected[0];
    g.cursor = Some(g.field_rect().center());
    let mut mouse = ButtonInput::default();
    tap(&mut g, &[KeyF]);
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(g.unit(id).unwrap().orders.is_empty());
    tap(&mut g, &[]);
    mouse.clear();
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(matches!(
        g.unit(id).unwrap().orders.as_slice(),
        [Command::Fast(_)]
    ));
    assert!(g.mode == Mode::Move);
}

#[test]
fn responsive_drag_previews_additive_selection_without_sticky_units() {
    let mut g = opening();
    let ids = g.selected[..3].to_vec();
    let center = g.field_rect().center();
    for (&id, offset) in ids.iter().zip([-100., 0., 100.]) {
        let pos = g.ground(center + Vec2::X * offset);
        g.displayed.insert(id, pos.into());
    }
    g.view.state.units.retain(|u| ids.contains(&u.id));
    g.selected = vec![ids[0]];
    let mut mouse = ButtonInput::default();
    g.cursor = Some(center - Vec2::splat(28.));
    mouse.press(MouseButton::Left);
    g.pointer(&mouse, true);
    mouse.clear();
    g.cursor = Some(center + vec2(135., 28.));
    g.pointer(&mouse, true);
    assert_eq!(g.selected, ids);
    g.cursor = Some(center + Vec2::splat(28.));
    g.pointer(&mouse, true);
    assert_eq!(g.selected, ids[..2]);
    g.pointer(&mouse, false);
    assert_eq!(g.selected, ids[..2], "Shift lifted before button-up");
    g.cursor = g.drag;
    mouse.release(MouseButton::Left);
    g.pointer(&mouse, true);
    assert_eq!(g.selected, ids[..1], "box collapsed to its starting point");
}

#[test]
fn responsive_queue_preview_survives_shift_release_and_cancels_over_a_panel() {
    let mut g = opening();
    g.selected.truncate(1);
    let id = g.selected[0];
    let center = g.field_rect().center();
    click(&mut g, center, MouseButton::Right, false);
    for leave_field in [true, false] {
        let mut mouse = ButtonInput::default();
        let target = center + Vec2::X * 110.;
        g.cursor = Some(target);
        mouse.press(MouseButton::Right);
        g.pointer(&mouse, true);
        mouse.clear();
        g.pointer(&mouse, false);
        assert_eq!(g.order_preview(), Some((target, true)));
        if leave_field {
            g.cursor = Some(hud::mini(&g).center());
        }
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        assert!(g.order_preview().is_none());
        assert_eq!(
            g.unit(id).unwrap().orders.len(),
            if leave_field { 1 } else { 2 }
        );
    }
}

fn input_app(g: Game) -> App {
    let mut app = App::new();
    app.insert_resource(g)
        .init_resource::<Time>()
        .init_resource::<Clipboard>()
        .init_resource::<UiScale>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, input);
    app
}

#[test]
fn tapped_travel_keys_wait_for_one_destination() {
    for key in [KeyM, KeyF, KeyR, KeyT] {
        for button in [MouseButton::Left, MouseButton::Right] {
            let mut g = opening();
            g.perform(Action::Vote);
            g.selected.truncate(1);
            let id = g.selected[0];
            let p = g.field_rect().center();
            tap(&mut g, &[key]);
            tap(&mut g, &[]);
            tap(&mut g, &[]);
            click(&mut g, p, button, false);
            assert!(
                matches!(
                    (key, g.unit(id).unwrap().orders.as_slice()),
                    (KeyM, [Command::Move(_)])
                        | (KeyF, [Command::Fast(_)])
                        | (KeyR, [Command::Reverse(_)])
                        | (KeyT, [Command::AttackMove(_)])
                ),
                "{key:?} {button:?}"
            );
            assert!(g.mode == Mode::Move);
            click(&mut g, p + Vec2::X * 110., MouseButton::Right, false);
            assert!(matches!(
                g.unit(id).unwrap().orders.as_slice(),
                [Command::Move(_)]
            ));
        }
    }
}

fn held_travel_key_orders(travel_key: KeyCode) -> Vec<Command> {
    let mut g = opening();
    g.selected.truncate(1);
    let id = g.selected[0];
    let p = g.field_rect().center();
    g.cursor = Some(p);
    let mut app = input_app(g);
    let frame = |app: &mut App, pressed: &[KeyCode], right| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        for key in [travel_key, ShiftLeft] {
            if pressed.contains(&key) {
                keys.press(key)
            } else {
                keys.release(key)
            }
        }
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        if right {
            mouse.press(MouseButton::Right)
        } else {
            mouse.release(MouseButton::Right)
        }
        app.update();
    };
    frame(&mut app, &[travel_key], true);
    frame(&mut app, &[travel_key], false);
    frame(&mut app, &[travel_key], false);
    app.world_mut().resource_mut::<Game>().cursor = Some(p + Vec2::X * 110.);
    frame(&mut app, &[travel_key, ShiftLeft], true);
    frame(&mut app, &[travel_key, ShiftLeft], false);
    frame(&mut app, &[travel_key], false);
    frame(&mut app, &[], false);
    let g = app.world().resource::<Game>();
    assert!(g.mode == Mode::Move);
    g.unit(id).unwrap().orders.clone()
}

#[test]
fn held_fast_move_repeats_without_leaving_a_tap_on_release() {
    assert!(matches!(
        held_travel_key_orders(KeyF).as_slice(),
        [Command::Fast(_), Command::Fast(_)]
    ));
}

#[test]
fn held_attack_move_repeats_without_leaving_a_tap_on_release() {
    assert!(matches!(
        held_travel_key_orders(KeyT).as_slice(),
        [Command::AttackMove(_), Command::AttackMove(_)]
    ));
}

#[test]
fn quick_tap_and_formation_share_a_frame_without_latching_the_next_order() {
    let mut g = opening();
    g.selected.truncate(3);
    let p = g.field_rect().center();
    g.cursor = Some(p);
    let mut app = input_app(g);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyF);
    keys.release(KeyF);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    let world = app.world_mut();
    world.resource_mut::<ButtonInput<KeyCode>>().clear();
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    mouse.clear();
    mouse.release(MouseButton::Right);
    world.resource_mut::<Game>().cursor = Some(p + Vec2::X * 110.);
    app.update();
    let g = app.world().resource::<Game>();
    assert!(g.notice.contains("Formation"), "{}", g.notice);
    assert!(
        g.selected
            .iter()
            .all(|&id| matches!(g.unit(id).unwrap().orders.as_slice(), [Command::Fast(_)]))
    );
    assert!(g.mode == Mode::Move);
}

#[test]
fn a_tap_can_queue_on_the_minimap_or_be_cancelled() {
    let mut g = opening();
    g.selected.truncate(1);
    let id = g.selected[0];
    let p = g.field_rect().center();
    click(&mut g, p, MouseButton::Right, false);
    let mini = hud::mini(&g);
    let dest =
        mini.center() + Vec2::from(g.ground(p + Vec2::X * 110.)) * mini.width() / g.map().size;
    tap(&mut g, &[KeyF]);
    tap(&mut g, &[]);
    click(&mut g, dest, MouseButton::Right, true);
    assert!(matches!(
        g.unit(id).unwrap().orders.as_slice(),
        [Command::Move(_), Command::Fast(_)]
    ));
    assert!(g.mode == Mode::Move);
    for cancel in [Escape, KeyM] {
        tap(&mut g, &[KeyF]);
        tap(&mut g, &[]);
        tap(&mut g, &[cancel]);
        assert!(g.mode == Mode::Move && !g.confirm && g.selected == [id]);
    }
}

#[test]
fn reliability_pausing_on_right_release_keeps_the_pending_order() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.selected.truncate(1);
    let id = g.selected[0];
    g.cursor = Some(g.field_rect().center());
    let mut app = input_app(g);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    assert!(app.world().resource::<Game>().order_in_progress());
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.clear();
    mouse.release(MouseButton::Right);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyP);
    app.update();
    let g = app.world().resource::<Game>();
    assert!(g.paused);
    assert!(!g.order_in_progress());
    assert_eq!(g.unit(id).unwrap().orders.len(), 1);
}

#[test]
fn contextual_empty_tank_disables_impossible_commands_on_keys_and_toolbar() {
    let mut g = opening();
    g.perform(Action::Vote);
    let unit = &mut g.view.state.units[0];
    unit.kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    unit.mounted = None;
    let id = unit.id;
    g.view.state.units.retain(|u| u.id == id);
    g.selected = vec![id];
    for (key, action) in [
        (KeyQ, Action::Command(Command::Unload)),
        (KeyE, Action::Mode(Mode::UnloadAt)),
        (KeyY, Action::Command(Command::DigIn)),
        (KeyX, Action::Command(Command::Sell)),
        (KeyV, Action::Command(Command::Evacuate)),
    ] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert!(
            !hud::layout(&g).iter().any(|i| i.action == Some(action)),
            "{key:?} toolbar"
        );
        assert!(g.keyboard(&keys).is_none(), "{key:?} shortcut");
        assert!(!g.notice.is_empty());
    }
}

#[test]
fn ground_fire_and_unload_at_keys_follow_the_selected_units() {
    let mut g = opening();
    tap(&mut g, &[KeyI]);
    assert!(g.mode == Mode::Move);
    assert_eq!(g.notice, "Available in battle");
    g.perform(Action::Vote);
    for (key, mode) in [(KeyI, Mode::AttackGround), (KeyE, Mode::UnloadAt)] {
        let action = Action::Mode(mode);
        assert!(hud::layout(&g).iter().any(|i| i.action == Some(action)));
        tap(&mut g, &[key]);
        assert!(g.mode == mode);
    }
}

#[test]
fn contextual_mixed_air_and_infantry_keep_both_shortcuts_available() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.perform(Action::Command(Command::Unload));
    g.perform(Action::All);
    let mut pair = g
        .view
        .state
        .units
        .iter_mut()
        .filter(|u| g.selected.contains(&u.id));
    let plane = pair.next().unwrap();
    plane.kind = catalog()
        .units
        .iter()
        .position(|u| u.category == "AIR")
        .unwrap();
    let soldier = pair.next().unwrap();
    soldier.kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_trooper")
        .unwrap();
    g.selected = vec![plane.id, soldier.id];
    for (key, action) in [(KeyY, Command::DigIn), (KeyV, Command::Evacuate)] {
        let action = Action::Command(action);
        assert_eq!(g.eligible_count(action), 1);
        assert!(
            hud::layout(&g).iter().any(|i| i.action == Some(action)),
            "{key:?} toolbar"
        );
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert!(g.keyboard(&keys) == Some(action), "{key:?} shortcut");
    }
}

#[test]
fn contextual_lobby_refund_and_exit_obey_phase_and_unit_state() {
    let mut g = opening();
    let unload = Action::Command(Command::Unload);
    let refund = Action::Command(Command::Sell);
    assert_eq!(g.eligible_count(refund), g.selected.len());
    assert_eq!(g.eligible_count(unload), 0);
    g.perform(Action::Vote);
    let id = g.state().units.iter().find_map(|u| u.mounted).unwrap();
    g.selected = vec![id];
    assert_eq!(g.eligible_count(refund), 0);
    assert_eq!(g.eligible_count(unload), 1);
    let unit = g.view.state.units.iter_mut().find(|u| u.id == id).unwrap();
    unit.routing = true;
    assert!(!g.toolbar_enabled(unload));
    assert!(!g.toolbar_enabled(Action::Mode(Mode::Fast)));
    assert!(!g.toolbar_enabled(Action::Command(Command::Stop)));
    assert!(g.toolbar_enabled(Action::Clear));
    assert!(g.blocked_reason(unload).contains("routing"));
}

#[test]
fn contextual_hold_toggle_ignores_units_unable_to_change_fire_policy() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.selected.truncate(2);
    for u in &mut g.view.state.units {
        u.return_fire = u.id == g.selected[0];
        u.routing = u.id == g.selected[1];
    }
    let action = Action::Command(Command::ReturnFire(false));
    let mut keys = ButtonInput::default();
    keys.press(KeyZ);
    assert!(g.keyboard(&keys) == Some(action));
    assert!(hud::layout(&g).iter().any(|i| i.action == Some(action)));
}

#[test]
fn contextual_loaded_transports_and_evacuating_planes_explain_the_actual_block() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.launch_test_plane();
    let loaded = g.state().units.iter().find_map(|u| u.mounted).unwrap();
    let step = g.map().size / 100.;
    let water = (-49..=49)
        .flat_map(|x| (-49..=49).map(move |z| [x as f32 * step, z as f32 * step]))
        .find(|&p| !g.map().ground(p))
        .unwrap();
    g.view
        .state
        .units
        .iter_mut()
        .find(|u| u.id == loaded)
        .unwrap()
        .pos = water;
    g.selected = vec![loaded];
    tap(&mut g, &[KeyQ]);
    assert!(g.notice.contains("ground"), "{}", g.notice);
    let plane = g.view.state.units.iter_mut().find(|u| u.plane()).unwrap();
    plane.returning = true;
    g.selected = vec![plane.id];
    tap(&mut g, &[KeyV]);
    assert!(g.notice.contains("evacuating"), "{}", g.notice);
}

#[test]
fn select_all_then_unload_selects_passengers_and_reports_the_mixed_result() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    tap(&mut g, &[ControlLeft, KeyA]);
    let total = g.selected.len();
    let passengers: Vec<_> = g
        .state()
        .units
        .iter()
        .filter_map(|u| {
            let carrier = u.mounted?;
            g.selected.contains(&carrier).then_some((u.id, carrier))
        })
        .collect();
    let loaded = passengers
        .iter()
        .map(|&(_, carrier)| carrier)
        .collect::<HashSet<_>>()
        .len();
    assert!(loaded > 0 && loaded < total);

    tap(&mut g, &[KeyQ]);
    for (id, _) in passengers {
        assert!(g.unit(id).unwrap().mounted.is_none());
        assert!(g.selected.contains(&id));
    }
    assert!(
        g.notice.contains(&format!("{loaded} of {total}")),
        "{}",
        g.notice
    );
    assert_eq!(
        g.order_feedback.new,
        Some(order_feedback::Response::Accepted)
    );
}

#[test]
fn reliability_p_and_pause_button_toggle_once() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.cursor = Some(
        hud::layout(&g)
            .into_iter()
            .find(|item| item.action == Some(Action::Pause))
            .unwrap()
            .rect
            .center(),
    );
    let mut app = input_app(g);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyP);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert!(app.world().resource::<Game>().paused);
}

#[test]
fn responsive_local_press_preview_and_release_reach_the_same_update() {
    let mut g = opening();
    let id = g.selected[0];
    let target = g.field_rect().center();
    let unit = g.unit(id).unwrap();
    let unit_screen = field::unit_anchor(&g, unit, unit.pos);
    g.perform(Action::Clear);
    let mut app = input_app(g);
    let update = |app: &mut App, cursor: Vec2, button, press| {
        app.world_mut().resource_mut::<Game>().cursor = Some(cursor);
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        buttons.clear();
        if press {
            buttons.press(button);
        } else {
            buttons.release(button);
        }
        app.update();
    };
    update(&mut app, unit_screen, MouseButton::Left, true);
    assert_eq!(app.world().resource::<Game>().selected, [id]);
    update(&mut app, unit_screen, MouseButton::Left, false);
    update(&mut app, target, MouseButton::Right, true);
    let game = app.world().resource::<Game>();
    assert_eq!(game.order_preview(), Some((target, false)));
    assert!(game.unit(id).unwrap().orders.is_empty());
    assert!(
        hud::layout(game).iter().any(|item| item.action.is_none()
            && item.caption().0 == game.order_caption().0
            && game.field_rect().contains(item.rect.center())),
        "missing order preview at {target}"
    );

    let tick = game.state().tick;
    update(&mut app, target, MouseButton::Right, false);
    let game = app.world().resource::<Game>();
    assert_eq!(game.state().tick, tick);
    assert!(game.order_preview().is_none());
    assert!(game.notice.contains("Accepted"));
    assert_eq!(game.unit(id).unwrap().orders.len(), 1);
}

#[test]
fn unload_selects_the_passenger_for_an_immediate_dig_in() {
    let mut g = opening();
    g.perform(Action::Vote);
    let (squad, carrier) = g
        .state()
        .units
        .iter()
        .find_map(|u| {
            let carrier = u.mounted?;
            (u.owner == g.team() && catalog().units[u.kind].category == "INF")
                .then_some((u.id, carrier))
        })
        .unwrap();
    g.perform(Action::Select(carrier));
    tap(&mut g, &[KeyQ]);
    assert_eq!(g.selected, [squad]);
    tap(&mut g, &[KeyY]);
    assert_eq!(g.unit(squad).unwrap().orders, [Command::DigIn]);
}

#[test]
fn carrier_clicks_move_to_a_town_and_leave_occupying_to_infantry() {
    let mut g = opening();
    g.perform(Action::Vote);
    let (infantry, carrier) = g
        .state()
        .units
        .iter()
        .find_map(|u| {
            let carrier = u.mounted?;
            let kind = &catalog().units[g.unit(carrier)?.kind];
            kind.can_be_transported.then_some((u.id, carrier))
        })
        .unwrap();
    let pos = g.map().buildings[0].pos;
    assert_eq!(g.building_target(pos), Some(0));
    g.selected = vec![carrier];
    assert_eq!(g.point_command(pos, None), Ok(Command::Move(pos)));
    g.perform(Action::Command(Command::Unload));
    assert!(g.unit(infantry).unwrap().can_enter_building());
    assert_eq!(g.selected, [infantry]);
    g.selected.push(carrier);
    assert_eq!(g.point_command(pos, None), Ok(Command::Garrison(0)));

    g.selected = vec![infantry];
    g.focus_point(pos);
    tap(&mut g, &[KeyM]);
    let roof = g.project(pos);
    click(&mut g, roof, MouseButton::Left, false);
    assert_eq!(g.unit(infantry).unwrap().orders, [Command::Garrison(0)]);
    assert_eq!(g.selected, [infantry]);
}

#[test]
#[ignore = "local UDP"]
fn responsive_guest_feedback_precedes_host_confirmation() {
    use std::time::{Duration, Instant};
    let host = Session::host(true);
    let deadline = Instant::now() + Duration::from_secs(15);
    let pause = || {
        assert!(Instant::now() < deadline, "guest receipt deadline");
        std::thread::sleep(Duration::from_millis(2));
    };
    let invite = loop {
        let view = host.view();
        assert!(view.error.is_none(), "{:?}", view.error);
        if let Some(invite) = view.invite {
            break invite;
        }
        pause();
    };
    let mut g = Game::default();
    g.launch(Room::Guest);
    g.session = Some(Session::join(invite));
    while !host.open_deployment() {
        pause();
    }
    while !g.can_order() {
        pause();
        g.sync();
    }
    g.perform(Action::Starter);
    while g.selected.is_empty() {
        pause();
        g.sync();
    }
    g.selected.truncate(1);
    g.diagnostics = Some(String::new());
    let p = g.field_rect().center();
    let start = Instant::now();
    click(&mut g, p, MouseButton::Right, false);
    std::hint::black_box(hud::layout(&g));
    let immediate = start.elapsed();
    assert!(g.notice.contains("Pending"), "{}", g.notice);
    assert!(g.history.first_order.is_none());
    assert!(g.pending_orders.last().unwrap().destination.is_some());
    while !g.pending_orders.is_empty() {
        pause();
        g.sync();
    }
    std::hint::black_box(hud::layout(&g));
    assert!(
        g.notice.contains("Accepted") && g.notice.contains("ms"),
        "{}",
        g.notice
    );
    assert!(g.history.first_order.is_some());
    eprintln!(
        "Guest click through pending HUD {immediate:?}, host response through HUD {:?}, including polling",
        start.elapsed()
    );
    assert!(g.order(Order::Buy {
        card: 99,
        pos: [0.; 2]
    }));
    assert!(g.notice.contains("Pending"));
    while !g.pending_orders.is_empty() {
        pause();
        g.sync();
    }
    assert!(g.notice.contains("Rejected by host"));
}

#[test]
fn ally_badge_inspects_live_stats_without_taking_command_or_replacing_a_group() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.guidance_dismissed = true;
    g.sim = None;
    g.zoom = g.zoom_for_width(480.);
    g.focus_point([-8020., 0.]);
    let mut own = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == g.team() && u.present())
        .unwrap()
        .clone();
    own.pos = [-8090., 0.];
    let mut ally = own.clone();
    ally.id = g.state().next_id;
    ally.owner = 2;
    ally.pos = [-7970., 0.];
    ally.ammo = vec![4, 7];
    let (me, other) = (own.id, ally.id);
    g.view.state.units = vec![own, ally];
    g.perform(Action::Select(me));
    tap(&mut g, &[ControlLeft, Digit3]);
    let button = |g: &Game, action| {
        hud::layout(g)
            .into_iter()
            .find(|item| item.action == Some(action))
            .unwrap()
            .rect
            .center()
    };
    let badge = button(&g, Action::Select(other));
    click(&mut g, badge, MouseButton::Left, true);
    assert_eq!(g.selected, [me]);
    assert_eq!(g.inspected, None);
    click(&mut g, badge, MouseButton::Left, false);
    let has = |g: &Game, text: &str| hud::layout(g).iter().any(|i| i.caption().0.contains(text));
    assert!(has(&g, "ALLY"));
    assert_eq!(
        hud::stat_value(&hud::layout(&g), hud::Icon::Ammo),
        Some("11")
    );
    assert!(g.selected.is_empty() && g.highlighted(other));
    assert_eq!(g.eligible_count(Action::Mode(Mode::Fast)), 0);
    assert!(
        !hud::layout(&g)
            .iter()
            .any(|i| matches!(i.action, Some(Action::Mode(_))))
    );
    g.view.state.units[1].ammo[0] = 1;
    g.sync_selection();
    assert_eq!(
        hud::stat_value(&hud::layout(&g), hud::Icon::Ammo),
        Some("8")
    );
    g.view.state.units[1].mounted = Some(me);
    g.sync_selection();
    assert!(g.inspected.is_none() && !has(&g, "ALLY"));
    g.view.state.units[1].mounted = None;
    g.perform(Action::Select(other));
    tap(&mut g, &[Tab]);
    let p = g.project(g.unit(other).unwrap().pos);
    assert!(p.distance(g.field_rect().center()) < 1.);
    let before = g.state().units.clone();
    tap(&mut g, &[KeyF]);
    let destination = g.field_rect().center() + Vec2::Y * 76.;
    click(&mut g, destination, MouseButton::Right, false);
    assert_eq!(g.state().units, before);
    assert!(g.pending_orders.is_empty());
    tap(&mut g, &[ControlLeft, Digit3]);
    tap(&mut g, &[Digit3]);
    assert_eq!(g.selected, [me]);
    assert_eq!(g.inspected, None);
    g.perform(Action::Select(other));
    let close = button(&g, Action::Clear);
    click(&mut g, close, MouseButton::Left, false);
    assert_eq!(g.inspected, None);
    g.perform(Action::Select(other));
    tap(&mut g, &[Escape]);
    assert!(!g.confirm && g.inspected.is_none());
}

#[test]
fn reinforcements_default_to_fast_and_keep_explicit_arrival_choices() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Card(0));
    assert!(g.mode == Mode::Move);
    g.perform(Action::Clear);
    g.perform(Action::Vote);
    let sim = g.sim.as_mut().unwrap();
    sim.credits[0] = 5000;
    g.sync();
    let pos = g.map().zones[0].pos;
    let card = g.state().remaining[0].iter().position(|&n| n >= 5).unwrap();
    g.perform(Action::Card(card));
    assert!(g.mode == Mode::Fast);
    g.target(pos, false, None);
    assert_eq!(g.state().deliveries[0].movement, Travel::Fast);
    assert!(g.mode == Mode::Move && !g.placing());

    g.perform(Action::Card(card));
    tap(&mut g, &[KeyR]);
    tap(&mut g, &[]);
    g.target(pos, true, None);
    assert_eq!(g.state().deliveries[1].movement, Travel::Reverse);
    assert!(g.placing() && g.mode == Mode::Fast);
    g.target(pos, true, None);
    assert_eq!(g.state().deliveries[2].movement, Travel::Fast);
    tap(&mut g, &[KeyM]);
    g.target(pos, false, None);
    assert_eq!(g.state().deliveries[3].movement, Travel::Normal);
    assert!(g.mode == Mode::Move && !g.placing());
}

#[test]
fn smoke_controls_share_ammo_and_only_spend_the_requested_charge() {
    let mut g = opening();
    g.perform(Action::Vote);
    let s = g.sim.as_mut().unwrap();
    let p = [-2200., 0.];
    s.units = [
        "sdf_mortar_team",
        "sdf_tremor_cannon",
        "sdf_trooper",
        "sdf_bastion_mbt",
    ]
    .iter()
    .enumerate()
    .map(|(i, name)| {
        let kind = catalog().units.iter().position(|k| k.id == *name).unwrap();
        let guns = &catalog().units[kind].weapons;
        Unit {
            id: i as u32 + 1,
            kind,
            pos: [p[0], p[1] + i as f32 * 20.],
            hp: 5.,
            morale: 100.,
            ammo: guns.iter().map(|w| w.ammo).collect(),
            timers: vec![0.; guns.len()],
            ..default()
        }
    })
    .collect();
    g.sync();
    g.zoom = g.zoom_for_width(300.);
    g.focus_point(p);
    g.selected = vec![1, 2];
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        for action in [
            Action::Mode(Mode::SmokeShell),
            Action::Mode(Mode::SmokeGrenade),
            Action::Command(Command::HullSmoke),
        ] {
            let items = hud::layout(&g);
            let button = items
                .iter()
                .find(|item| item.action == Some(action))
                .unwrap();
            assert!(hud::hit(&g, button.rect.center()) == Some(action));
        }
    }
    tap(&mut g, &[KeyB]);
    assert!(g.mode == Mode::SmokeShell);
    tap(&mut g, &[KeyB]);
    assert!(g.mode == Mode::SmokeGrenade);
    tap(&mut g, &[KeyB]);
    assert_eq!(g.state().canisters.len(), 3);
    assert!(!g.toolbar_enabled(Action::Command(Command::HullSmoke)));
    tap(&mut g, &[KeyB]);
    tap(&mut g, &[KeyB]);
    assert!(g.mode == Mode::SmokeGrenade);
    let point = g.project([-2175., 0.]);
    click(&mut g, point, MouseButton::Left, false);
    assert_eq!(g.state().canisters.len(), 4);
    assert!(!g.toolbar_enabled(Action::Mode(Mode::SmokeGrenade)));
    tap(&mut g, &[KeyB]);
    assert!(g.mode == Mode::SmokeShell);
    assert!(g.artillery_preview().is_some());
    click(&mut g, point, MouseButton::Left, false);
    assert!(
        g.state()
            .units
            .iter()
            .take(2)
            .all(|u| matches!(u.orders.first(), Some(Command::SmokeShell(_))))
    );

    g.selected = vec![3];
    tap(&mut g, &[KeyB]);
    assert!(g.mode == Mode::SmokeGrenade);
    let grenade = g.project([-2175., 40.]);
    click(&mut g, grenade, MouseButton::Left, false);
    assert!(g.unit(3).unwrap().smoke_spent);
    g.selected = vec![4];
    tap(&mut g, &[KeyB]);
    assert!(g.unit(4).unwrap().smoke_spent);
    assert_eq!(g.state().canisters.len(), 8);
    tap(&mut g, &[KeyB]);
    assert!(g.notice.contains("supply truck"));
    assert_eq!(g.state().canisters.len(), 8);
}

#[test]
fn space_halts_orders_in_solo_and_z_toggles_the_eligible_group_together() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.selected.truncate(2);
    let id = g.selected[0];
    g.perform(Action::Command(Command::Fast([-2200., 0.])));
    assert!(!g.unit(id).unwrap().orders.is_empty());
    tap(&mut g, &[Space]);
    assert!(g.unit(id).unwrap().orders.is_empty());
    assert!(!g.paused);

    g.sim
        .as_mut()
        .unwrap()
        .units
        .iter_mut()
        .find(|u| u.id == id)
        .unwrap()
        .return_fire = true;
    g.sync();
    assert!(!g.holding_fire());
    tap(&mut g, &[KeyZ]);
    assert!(g.holding_fire());
    g.perform(Action::Command(Command::ReturnFire(false)));
    assert!(g.controlled_selection().all(|u| !u.return_fire));
}
