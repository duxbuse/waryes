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
    if let Some(action) = g.keyboard(&input) {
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
    for (&id, p) in g.selected.iter().zip(points) {
        let [Command::Move(dest)] = g.unit(id).unwrap().orders.as_slice() else {
            panic!("expected move");
        };
        assert!(g.project(*dest).distance(p) < 5.);
    }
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
        (KeyA, Mode::Attack),
        (KeyR, Mode::Reverse),
    ] {
        tap(&mut g, &[key]);
        assert!(g.mode == movement);
        click(&mut g, p, MouseButton::Right, false);
        tap(&mut g, &[key]);
        click(&mut g, p + Vec2::X * 110., MouseButton::Right, true);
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
    tap(&mut g, &[KeyA]);
    let p = g.map().buildings[0].pos;
    g.target(p, false, None);
    assert!(
        g.selected
            .iter()
            .any(|&id| g.unit(id).unwrap().orders == [Command::AttackBuilding(0)])
    );
}

#[test]
fn e_can_exit_a_building_and_unload_a_carrier_together() {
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
    g.selected = vec![id, carrier];
    tap(&mut g, &[KeyE]);
    assert_eq!(g.unit(id).unwrap().orders, [Command::Ungarrison]);
    assert!(!g.state().units.iter().any(|u| u.mounted == Some(carrier)));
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
fn shift_drag_queues_one_order_at_release_and_hides_preview() {
    let mut g = opening();
    g.selected.truncate(3);
    let center = g.field_rect().center();
    click(&mut g, center, MouseButton::Right, false);
    let mut input = ButtonInput::default();
    input.press(MouseButton::Right);
    g.cursor = Some(center + Vec2::Y * 70.);
    g.pointer(&input, true);
    input.clear();
    g.cursor = Some(center - Vec2::Y * 80.);
    g.pointer(&input, true);
    assert!(g.formation_preview().is_empty());
    input.release(MouseButton::Right);
    g.pointer(&input, true);
    for &id in &g.selected {
        assert_eq!(g.unit(id).unwrap().orders.len(), 2);
    }
}
