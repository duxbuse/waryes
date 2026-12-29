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
fn team_ping_keys_mark_terrain_and_minimap_without_changing_orders() {
    use isle_rules::PingKind::*;
    let mut g = opening();
    let selected = g.selected.clone();
    let units = g.state().units.clone();
    g.choose_mode(Mode::Fast);
    let ground = g.field_rect().center();
    let mini = hud::mini(&g);
    for (button, kind, cursor, expected) in [
        (F1, EnemySpotted, ground, g.ground(ground)),
        (F2, ArtilleryHere, mini.center(), [0., 0.]),
        (F3, Attack, ground, g.ground(ground)),
        (
            F4,
            WatchOut,
            mini.center() + mini.size() * vec2(-0.25, 0.25),
            [-5000., 5000.],
        ),
    ] {
        g.cursor = Some(cursor);
        tap(&mut g, &[button]);
        assert_eq!(g.state().pings.len(), 1);
        let p = g.state().pings[0];
        assert_eq!((p.kind, p.pos), (kind, expected));
        assert_eq!(g.selected, selected);
        assert_eq!(g.state().units, units);
        assert!(g.mode == Mode::Fast && g.buying.is_none());
        assert!(!g.confirm && g.guide.is_none() && g.diagnostics.is_none());
        for _ in 0..isle_rules::PING_COOLDOWN {
            g.sim.as_mut().unwrap().step();
        }
        g.sync_frame();
    }
}

#[test]
fn team_pings_ignore_overlays_modified_shortcuts_and_replays() {
    let mut g = opening();
    for cursor in [
        None,
        Some(vec2(50., 18.)),
        Some(hud::mini(&g).min - Vec2::Y * 20.),
    ] {
        g.cursor = cursor;
        tap(&mut g, &[F3]);
    }
    g.cursor = Some(g.field_rect().center());
    tap(&mut g, &[AltLeft, F4]);
    tap(&mut g, &[ControlLeft, F2]);
    tap(&mut g, &[ShiftLeft, F4]);
    assert!(g.buying.is_some());
    g.guide = Some(0);
    tap(&mut g, &[F1]);
    g.guide = None;
    g.history.cursor = Some(0);
    tap(&mut g, &[F1]);
    assert!(g.state().pings.is_empty());
    g.history.cursor = None;
    tap(&mut g, &[F1]);
    assert!(g.buying.is_some() && g.state().pings.len() == 1);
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
    tap(&mut g, &[Slash]);
    assert_eq!(g.guide, Some(0));
    tap(&mut g, &[Slash]);
    tap(&mut g, &[ControlLeft, F12]);
    assert!(g.diagnostics.is_some());
    tap(&mut g, &[Backquote]);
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
    for (key, movement) in [(KeyF, Mode::Fast), (KeyR, Mode::Reverse)] {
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
            (Command::Fast(_), Mode::Fast) | (Command::Reverse(_), Mode::Reverse)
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
fn right_click_undeploys_just_the_clicked_purchase_with_or_without_a_selection() {
    for group in [false, true] {
        let mut g = opening();
        let (squad, carrier) = g
            .state()
            .units
            .iter()
            .find_map(|u| u.mounted.map(|id| (u.id, id)))
            .unwrap();
        let unit = g.unit(carrier).unwrap();
        let (card, pos) = (unit.card, unit.pos);
        let credits = g.state().credits[0];
        let stock = g.available(card);
        g.zoom = g.zoom_for_width(480.);
        g.focus_point(pos);
        let p = if group {
            assert!(g.selected.contains(&carrier));
            button(&g, Action::Select(carrier))
        } else {
            g.perform(Action::Clear);
            field::unit_anchor(&g, g.unit(carrier).unwrap(), pos)
        };
        let mut rest = g.selected.clone();
        rest.retain(|&id| id != carrier);
        let mut mouse = ButtonInput::default();
        g.cursor = Some(p);
        mouse.press(MouseButton::Right);
        g.pointer(&mouse, false);
        assert!(g.unit(carrier).is_some());
        assert_eq!(g.order_caption(), ("Undeploy", true));
        mouse.clear();
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        assert!(g.unit(carrier).is_none() && g.unit(squad).is_none());
        assert_eq!(g.selected, rest);
        assert_eq!(g.available(card), stock + 1);
        assert_eq!(g.state().credits[0], credits + g.deck().cards[card].cost());
        assert!(g.controlled_selection().all(|u| u.orders.is_empty()));
    }
}

#[test]
fn a_right_drag_or_modified_click_on_a_deployment_never_refunds_it() {
    let mut g = opening();
    let id = g
        .controlled_selection()
        .find(|u| u.can_take_waypoint() && !u.can_fly())
        .unwrap()
        .id;
    g.perform(Action::Select(id));
    g.perform(Action::Inspect);
    let u = g.unit(id).unwrap();
    let p = field::unit_anchor(&g, u, u.pos);
    let mut mouse = ButtonInput::default();
    g.cursor = Some(p);
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, false);
    mouse.clear();
    g.cursor = Some(p + Vec2::X * 40.);
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(matches!(
        g.unit(id).unwrap().orders.as_slice(),
        [Command::Face(_)]
    ));
    click(&mut g, p, MouseButton::Right, true);
    assert!(g.unit(id).is_some());
    g.perform(Action::Mode(Mode::Move));
    click(&mut g, p, MouseButton::Right, false);
    assert!(g.unit(id).is_some());
    g.perform(Action::Vote);
    click(&mut g, p, MouseButton::Right, false);
    assert!(g.unit(id).is_some());
}

#[test]
fn deployment_drag_moves_a_single_purchase_and_undeploy_restores_stock_and_credits() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| c.transport.is_some())
        .unwrap();
    let before = (g.available(card), g.state().credits[0]);
    let gate = g.map().entries[0][1];
    g.perform(Action::Card(card));
    g.target(gate, false, None);
    let carrier = g.selected[0];
    let passenger = g
        .state()
        .units
        .iter()
        .find(|u| u.mounted == Some(carrier))
        .unwrap()
        .id;
    let paid = (g.available(card), g.state().credits[0]);
    g.perform(Action::Inspect);
    g.perform(Action::Clear);
    let mut mouse = ButtonInput::default();
    g.cursor = Some(field::unit_anchor(&g, g.unit(carrier).unwrap(), gate));
    mouse.press(MouseButton::Left);
    g.pointer(&mouse, false);
    let dest = (30..110)
        .map(|d| [gate[0] + d as f32, gate[1]])
        .find(|&p| g.state().deployable(0, card, p))
        .unwrap();
    g.cursor = Some(g.project(dest));
    mouse.clear();
    g.pointer(&mouse, false);
    assert_eq!(g.unit(carrier).unwrap().pos, gate);
    assert!(g.selection_box().is_none());
    assert_eq!(g.order_caption(), ("Redeploy", true));
    mouse.release(MouseButton::Left);
    g.pointer(&mouse, false);
    assert_eq!(g.selected, [carrier]);
    for id in [carrier, passenger] {
        let u = g.unit(id).unwrap();
        assert!(Vec2::from(u.pos).distance(dest.into()) < 0.1);
        assert!(u.orders.is_empty());
    }
    assert_eq!((g.available(card), g.state().credits[0]), paid);
    let refund = button(&g, Action::Command(Command::Sell));
    g.cursor = Some(refund);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.caption().contains("restore stock"))
    );
    click(&mut g, refund, MouseButton::Left, false);
    assert!(g.unit(carrier).is_none() && g.unit(passenger).is_none());
    assert!(g.selected.is_empty());
    assert_eq!((g.available(card), g.state().credits[0]), before);
}

#[test]
fn deployment_drag_cancels_over_hud_and_leaves_shift_and_battle_box_selection_intact() {
    let mut g = opening();
    let id = g.selected[0];
    let original = g.unit(id).unwrap().pos;
    g.perform(Action::Select(id));
    g.perform(Action::Inspect);
    for (battle, shift) in [(false, false), (false, true), (true, false)] {
        if battle {
            g.perform(Action::Vote);
        }
        let start = field::unit_anchor(&g, g.unit(id).unwrap(), original);
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        g.cursor = Some(start);
        g.pointer(&mouse, shift);
        mouse.clear();
        g.cursor = Some(start + Vec2::splat(40.));
        g.pointer(&mouse, false);
        assert_eq!(g.selection_box().is_some(), battle || shift);
        g.cursor = Some(hud::mini(&g).center());
        mouse.release(MouseButton::Left);
        g.pointer(&mouse, false);
        assert!(g.order_preview().is_none() && g.drag.is_none());
        assert_eq!(g.unit(id).unwrap().pos, original);
    }
}

#[test]
fn deployment_toolbar_retries_a_bad_drop_and_refunds_a_starter_group() {
    let mut g = opening();
    let pair = g.selected[..2].to_vec();
    g.selected = pair.clone();
    let move_now = button(&g, Action::Mode(Mode::Reposition));
    let refund = button(&g, Action::Command(Command::Sell));
    let plan = button(&g, Action::Mode(Mode::Move));
    assert!(move_now.x < refund.x && refund.x < plan.x);
    click(&mut g, move_now, MouseButton::Left, false);
    let outside = g.field_rect().center();
    assert!(
        !g.state()
            .deployable(0, g.unit(pair[0]).unwrap().card, g.ground(outside))
    );
    click(&mut g, outside, MouseButton::Left, false);
    assert!(g.mode == Mode::Reposition && g.notice.contains("deployment"));
    let gate = g.map().entries[0][1];
    let inside = g.project(gate);
    click(&mut g, inside, MouseButton::Left, false);
    assert!(g.mode == Mode::Move);
    assert!(pair.iter().all(|&id| {
        let u = g.unit(id).unwrap();
        u.orders.is_empty() && Vec2::from(u.pos).distance(gate.into()) < 350.
    }));
    let credits = g.state().credits[0];
    let cost = pair
        .iter()
        .map(|&id| g.deck().cards[g.unit(id).unwrap().card].cost())
        .sum::<u32>();
    click(&mut g, refund, MouseButton::Left, false);
    assert_eq!(g.state().credits[0], credits + cost);
    assert!(pair.iter().all(|&id| g.unit(id).is_none()));
    assert!(
        g.state()
            .units
            .iter()
            .all(|u| u.mounted.is_none_or(|id| !pair.contains(&id)))
    );
}

#[test]
fn direct_ground_fire_distinguishes_a_building_from_ground() {
    let mut g = opening();
    g.perform(Action::Vote);
    g.selected = g
        .controlled_selection()
        .filter(|u| !u.is_battery())
        .map(|u| u.id)
        .collect();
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
fn queued_drag_appends_the_previewed_formation_even_if_shift_is_released_first() {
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
        let slots = g.formation_preview();
        assert_eq!(slots.len(), 3);
        assert!(g.order_preview().is_none());
        let before: Vec<_> = slots
            .iter()
            .map(|(id, _)| g.unit(*id).unwrap().orders[0])
            .collect();
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, shift_held);
        for ((id, dest), first) in slots.into_iter().zip(before) {
            assert_eq!(g.unit(id).unwrap().orders, [first, Command::Move(dest)]);
        }
        assert!(g.notice.contains("Queued formation"), "{}", g.notice);
    }
}

#[test]
fn buying_a_plane_mid_battle_waits_for_airwing_selection_before_targeting() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Playing);
    g.perform(Action::Roster);
    let air = orders::CATEGORIES.iter().position(|&c| c == "AIR").unwrap();
    g.perform(Action::Category(air));
    let card = g.cards()[0];
    let stock = g.available(card);
    let balance = g.state().credits[0] - g.deck().cards[card].cost();
    let p = button(&g, Action::Card(card));
    click(&mut g, p, MouseButton::Left, false);
    assert!(g.airwing && !g.placing());
    assert!(g.order_feedback.pulse.is_none());
    assert!(g.state().deliveries.is_empty());
    let plane = &g.state().hangar[0];
    assert_eq!(plane.card, card);
    assert!(plane.ready <= g.state().tick);
    assert_eq!(g.available(card), stock - 1);
    assert_eq!(g.state().credits[0], balance);

    let id = plane.id;
    let p = button(&g, Action::TogglePlane(id));
    click(&mut g, p, MouseButton::Left, false);
    assert!(g.airwing, "keep the wing open to select more planes");
    assert_eq!(g.selected_planes, [id]);
    let p = g.field_rect().center();
    let dest = g.ground(p);
    click(&mut g, p, MouseButton::Left, false);
    assert!(g.state().hangar.is_empty());
    assert_eq!(g.state().deliveries[0].pos, dest);
    assert_eq!(g.available(card), stock - 1);
    assert_eq!(g.state().credits[0], balance);
}

fn button(g: &Game, action: Action) -> Vec2 {
    hud::layout(g)
        .into_iter()
        .find(|i| i.action == Some(action))
        .unwrap()
        .rect
        .center()
}

#[test]
fn airwing_rows_toggle_and_one_map_click_sends_the_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].category == "AIR")
        .unwrap();
    let s = g.sim.as_mut().unwrap();
    s.remaining[0][card] = 2;
    for _ in 0..2 {
        assert!(s.apply(0, Order::BuyPlane(card)));
    }
    let ids = [s.hangar[0].id, s.hangar[1].id];
    s.credits[0] = 0;
    g.sync();
    tap(&mut g, &[KeyO]);
    let rows = ids.map(|id| button(&g, Action::TogglePlane(id)));
    let target = g.field_rect().center() + vec2(55., 25.);
    click(&mut g, target, MouseButton::Left, false);
    assert!(g.airwing && g.state().deliveries.is_empty());
    for p in [rows[0], rows[1], rows[0]] {
        click(&mut g, p, MouseButton::Left, false);
    }
    assert_eq!(g.selected_planes, [ids[1]]);
    tap(&mut g, &[Escape]);
    assert!(!g.airwing && !g.placing());
    assert_eq!(g.state().hangar.len(), 2);

    tap(&mut g, &[KeyO]);
    click(&mut g, rows[0], MouseButton::Left, false);
    for action in [Action::Gate(Some(2)), Action::Mode(Mode::Fast)] {
        let p = button(&g, action);
        click(&mut g, p, MouseButton::Left, false);
    }
    let disable = Action::Command(Command::AutoEvade(false));
    let p = button(&g, disable);
    click(&mut g, p, MouseButton::Left, false);
    assert_eq!(g.selected_planes, [ids[0]]);
    assert!(g.state().hangar[0].crew.auto_evade_disabled);
    assert!(!g.state().hangar[1].crew.auto_evade_disabled);
    click(&mut g, rows[1], MouseButton::Left, false);
    assert_eq!(g.selected_planes, ids);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.caption() == "Auto evade · MIXED")
    );
    for action in [Action::Command(Command::AutoEvade(true)), disable] {
        let p = button(&g, action);
        click(&mut g, p, MouseButton::Left, false);
    }
    assert_eq!(g.selected_planes, ids);
    let items = hud::layout(&g);
    assert_eq!(
        items.iter().filter(|i| i.caption() == "Selected").count(),
        2
    );
    let empty = items.iter().find(|i| i.caption() == "Empty").unwrap();
    click(&mut g, empty.rect.center(), MouseButton::Left, false);
    assert!(g.state().deliveries.is_empty());
    let dest = g.ground(target);
    click(&mut g, target, MouseButton::Left, false);
    assert!(!g.airwing && !g.placing());
    assert!(g.state().hangar.is_empty());
    assert_eq!(g.state().deliveries.len(), 2);
    for d in &g.state().deliveries {
        assert_eq!((d.pos, d.gate, d.movement), (dest, 2, Travel::Fast));
        assert!(d.crew.unwrap().auto_evade_disabled);
    }
    assert_eq!(g.state().credits[0], 0);
    assert_eq!(g.available(card), 0);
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
    let p = button(&g, Action::TogglePlane(id));
    click(&mut g, p, MouseButton::Left, false);
    assert_eq!(g.selected_planes, [id]);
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
fn holding_inspect_tracks_the_same_visible_unit_until_release() {
    for mouse in [true, false] {
        let mut g = opening();
        g.perform(Action::Vote);
        let id = g.selected[0];
        g.perform(Action::Select(id));
        g.cursor = Some(button(&g, Action::Inspect));
        let center = g.field_rect().center();
        let mut app = input_app(g);
        if mouse {
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
        } else {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(ShiftLeft);
            keys.press(Tab);
        }
        app.update();
        let world = app.world_mut();
        world.resource_mut::<ButtonInput<MouseButton>>().clear();
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        for pos in [vec2(-3000., 140.), vec2(-2950., 156.)] {
            app.world_mut()
                .resource_mut::<Game>()
                .displayed
                .insert(id, pos);
            app.update();
            let g = app.world().resource::<Game>();
            assert!(
                g.project(pos.into()).distance(center) < 0.1,
                "mouse={mouse}"
            );
            assert_eq!(g.selected, [id]);
        }
        let focus = app.world().resource::<Game>().focus;
        let world = app.world_mut();
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        world.resource_mut::<ButtonInput<KeyCode>>().release(Tab);
        world
            .resource_mut::<Game>()
            .displayed
            .insert(id, Vec2::ZERO);
        app.update();
        assert_eq!(app.world().resource::<Game>().focus, focus);
    }
}

#[test]
fn losing_an_inspected_contact_ends_follow_without_switching_targets() {
    let mut g = opening();
    g.selected.clear();
    let mut contact = g
        .view
        .state
        .units
        .iter()
        .find(|u| u.present())
        .unwrap()
        .clone();
    contact.id = g.state().next_id;
    contact.owner = 1;
    contact.pos = [1500., -400.];
    g.inspected = Some(contact.id);
    g.view.state.units.push(contact.clone());
    let mut app = input_app(g);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(ShiftLeft);
    keys.press(Tab);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    let mut g = app.world_mut().resource_mut::<Game>();
    let focus = g.focus;
    assert!(g.project(contact.pos).distance(g.field_rect().center()) < 0.1);
    g.view.state.units.pop();
    g.sync_selection();
    app.update();
    assert_eq!(app.world().resource::<Game>().focus, focus);
    contact.pos = [2000., -500.];
    app.world_mut()
        .resource_mut::<Game>()
        .view
        .state
        .units
        .push(contact);
    app.update();
    assert_eq!(app.world().resource::<Game>().focus, focus);
}

#[test]
fn tapped_travel_keys_wait_for_one_destination() {
    for key in [KeyM, KeyF, KeyR] {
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
fn held_reverse_repeats_without_leaving_a_tap_on_release() {
    assert!(matches!(
        held_travel_key_orders(KeyR).as_slice(),
        [Command::Reverse(_), Command::Reverse(_)]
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
    tap(&mut g, &[KeyT]);
    assert!(g.mode == Mode::Move);
    assert_eq!(g.notice, "Available in battle");
    g.perform(Action::Vote);
    for (key, mode) in [(KeyT, Mode::AttackGround), (KeyE, Mode::UnloadAt)] {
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
            && item.caption() == game.order_caption().0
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
    let has = |g: &Game, text: &str| hud::layout(g).iter().any(|i| i.caption().contains(text));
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
            Action::Command(Command::CounterBattery(true)),
        ] {
            let items = hud::layout(&g);
            let button = items
                .iter()
                .find(|item| item.action == Some(action))
                .unwrap();
            assert!(hud::hit(&g, button.rect.center()) == Some(action));
        }
    }
    for enable in [true, false] {
        let action = Action::Command(Command::CounterBattery(enable));
        let button = hud::layout(&g)
            .into_iter()
            .find(|tile| tile.action == Some(action))
            .unwrap();
        click(&mut g, button.rect.center(), MouseButton::Left, false);
        for u in &g.state().units {
            assert_eq!(u.battery.counter_battery, enable && u.can_counter_battery());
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
    assert!(g.artillery_preview().is_none());
    click(&mut g, point, MouseButton::Left, false);
    assert!(g.notice.contains("minimum range"));
    assert!(g.state().units.iter().take(2).all(|u| u.orders.is_empty()));
    let target = [100., 0.];
    g.focus_point(target);
    let smoke = g.project(target);
    g.cursor = Some(smoke);
    assert!(g.artillery_preview().is_some());
    click(&mut g, smoke, MouseButton::Left, false);
    g.focus_point(p);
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
    assert_eq!(g.notice, "Smoke depleted");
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

#[test]
fn single_unit_right_drag_anchors_the_move_and_queues_the_facing() {
    for (mode, queue) in [
        (Mode::Move, false),
        (Mode::Fast, true),
        (Mode::Reverse, true),
    ] {
        let mut g = opening();
        g.perform(Action::Vote);
        let id = g
            .state()
            .units
            .iter()
            .find(|u| {
                u.owner == 0 && u.can_take_waypoint() && catalog().units[u.kind].category == "TNK"
            })
            .unwrap()
            .id;
        g.selected = vec![id];
        g.zoom = g.zoom_for_width(600.);
        g.focus_point([-2200., 0.]);
        let p = g.project([-2200., 0.]);
        let q = g.project([-2100., 0.]);
        if queue {
            g.issue_selection(Order::Command {
                ids: vec![id],
                action: Command::AttackGround([-2000., 0.]),
                queue: false,
            });
        }
        g.mode = mode;
        let before = g.unit(id).unwrap().orders.clone();
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Right);
        g.cursor = Some(p);
        g.pointer(&mouse, queue);
        let label = match mode {
            Mode::Fast => "Fast move",
            Mode::Reverse => "Reverse",
            _ => "Move",
        };
        assert_eq!(g.order_caption(), (label, true));
        mouse.clear();
        g.cursor = Some(q);
        g.pointer(&mouse, false);
        assert!(g.formation_preview().is_empty());
        assert_eq!(g.unit(id).unwrap().orders, before);
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        let orders = &g.unit(id).unwrap().orders;
        assert_eq!(orders.len(), before.len() + 2, "{orders:?}");
        assert!(orders.starts_with(&before));
        let dest = match (mode, orders[before.len()]) {
            (Mode::Move, Command::Move(p))
            | (Mode::Fast, Command::Fast(p))
            | (Mode::Reverse, Command::Reverse(p)) => p,
            _ => panic!("wrong movement {orders:?}"),
        };
        assert!(g.project(dest).distance(p) < 1.);
        assert!(
            matches!(orders.last(),Some(Command::Face(isle_rules::Facing::Heading(a))) if a.abs()<0.01)
        );
    }
}

#[test]
fn helicopter_right_drag_sets_facing_over_water_but_planes_keep_formation_orders() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let step = g.map().size / 100.;
    let water = (-40..=40)
        .flat_map(|x| (-40..=40).map(move |z| [x as f32 * step, z as f32 * step]))
        .find(|&p| !g.map().ground(p))
        .unwrap();
    g.zoom = g.zoom_for_width(600.);
    g.focus_point(water);
    let p = g.project(water);
    let q = g.project([water[0] + 70., water[1]]);
    for name in ["sdf_nova_aa", "sdf_grav_lander"] {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let sim = g.sim.as_mut().unwrap();
        sim.units = vec![Unit {
            id: 1,
            kind,
            pos: [water[0] - 160., water[1]],
            hp: catalog().units[kind].hp,
            ..default()
        }];
        g.sync();
        g.selected = vec![1];
        g.mode = Mode::Reverse;
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Right);
        g.cursor = Some(p);
        g.pointer(&mouse, false);
        mouse.clear();
        g.cursor = Some(q);
        g.pointer(&mouse, false);
        if g.unit(1).unwrap().plane() {
            assert!(g.facing_preview().is_none());
            assert_eq!(g.formation_preview().len(), 1);
            g.cancel_pointer();
            continue;
        }
        assert_eq!(g.order_caption(), ("Reverse and face", true));
        assert!(g.formation_preview().is_empty());
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        let orders = &g.unit(1).unwrap().orders;
        let [
            Command::Reverse(dest),
            Command::Face(isle_rules::Facing::Heading(heading)),
        ] = orders.as_slice()
        else {
            panic!("{orders:?}");
        };
        assert!(g.project(*dest).distance(p) < 1. && heading.abs() < 0.01);
    }
}

#[test]
fn wheeled_facing_caption_matches_the_press_and_drag() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let pos = [-8000., 0.];
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_wheeled_apc_mk1")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 1,
        kind,
        pos,
        hp: 5.,
        ..default()
    }];
    g.selected = vec![1];
    g.zoom = g.zoom_for_width(500.);
    g.focus_point(pos);
    let p = g.project(pos);
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Right);
    g.cursor = Some(p);
    g.pointer(&mouse, false);
    assert_eq!(g.order_caption(), ("Drive to turn", true));
    mouse.clear();
    g.cursor = Some(p + Vec2::Y * 90.);
    g.pointer(&mouse, false);
    assert!(g.facing_preview().unwrap().in_place);
    assert_eq!(g.order_caption(), ("Drive to turn", true));
}

#[test]
fn dragging_from_a_selected_tank_turns_it_in_place() {
    let mut g = opening();
    g.perform(Action::Vote);
    let tank = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == 0 && u.present() && catalog().units[u.kind].category == "TNK")
        .unwrap();
    let (id, pos) = (tank.id, tank.pos);
    g.selected = vec![id];
    g.zoom = g.zoom_for_width(500.);
    g.focus_point(pos);
    let p = g.project(pos);
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Right);
    g.cursor = Some(p);
    g.pointer(&mouse, false);
    assert_eq!(g.order_caption(), ("Turn in place", true));
    mouse.clear();
    g.cursor = Some(p + Vec2::Y * 90.);
    g.pointer(&mouse, false);
    assert_eq!(g.order_caption(), ("Turn in place", true));
    assert!(g.formation_preview().is_empty());
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    let u = g.unit(id).unwrap();
    assert!(
        matches!(
            u.orders.as_slice(),
            [Command::Face(isle_rules::Facing::Heading(_))]
        ),
        "{:?}",
        u.orders
    );
    assert_eq!(u.pos, pos);
    assert!(u.path.is_empty());
}

#[test]
fn queue_unload_then_ground_fire_from_hotkeys_and_toolbar() {
    for toolbar in [false, true] {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let card = g
            .deck()
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_field_gun_bombast")
            .unwrap();
        let pos = g.map().entries[0][1];
        assert!(g.order(Order::Buy { card, pos }));
        g.perform(Action::Vote);
        let (gun, truck) = g
            .state()
            .units
            .iter()
            .find_map(|u| u.mounted.map(|t| (u.id, t)))
            .unwrap();
        g.selected = vec![truck];
        g.target([-1800., 0.], false, None);
        for (key, action) in [
            (KeyQ, Action::Command(Command::Unload)),
            (KeyT, Action::Mode(Mode::AttackGround)),
        ] {
            if toolbar {
                let p = hud::layout(&g)
                    .iter()
                    .find(|i| i.action == Some(action))
                    .unwrap()
                    .rect
                    .center();
                click(&mut g, p, MouseButton::Left, true);
            } else {
                tap(&mut g, &[ShiftLeft, key]);
            }
            assert!(g.unit(gun).unwrap().hitched());
            assert!(matches!(
                g.unit(truck).unwrap().orders.as_slice(),
                [Command::Move(_), Command::Unload]
            ));
        }
        assert!(g.mode == Mode::AttackGround);
        g.zoom = g.zoom_for_width(600.);
        g.focus_point([-600., 0.]);
        let p = g.project([-600., 0.]);
        click(&mut g, p, MouseButton::Left, false);
        assert_eq!(g.unit(truck).unwrap().orders.len(), 3, "{}", g.notice);
        assert!(g.notice.contains("Queued"), "{}", g.notice);
        assert!(g.mode == Mode::Move);
    }
}

#[test]
fn queued_formation_loads_two_guns_then_drives_unloads_and_fires() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_field_gun_bombast")
        .unwrap();
    for i in 0..2 {
        let pos = g.map().entries[0][i];
        assert!(g.order(Order::Buy { card, pos }));
    }
    g.perform(Action::Vote);
    let sim = g.sim.as_mut().unwrap();
    // The 120 m line needs dry ground on both sides of the highway.
    let mut trucks = Vec::new();
    for (u, z) in sim
        .units
        .iter_mut()
        .filter(|u| u.owner == 0 && u.present())
        .zip([-60., 60.])
    {
        u.pos = [-8900., z];
        trucks.push(u.id);
    }
    assert_eq!(trucks.len(), 2);
    g.sync();
    g.selected = trucks.clone();
    tap(&mut g, &[KeyQ]);
    let guns = g.selected.clone();
    assert_eq!(guns.len(), 2);
    // Each selected truck and its gun should share one position on the line.
    g.selected.extend(&trucks);
    g.target(g.unit(trucks[0]).unwrap().pos, false, Some(trucks[0]));
    for (&gun, &truck) in guns.iter().zip(&trucks) {
        assert_eq!(g.unit(gun).unwrap().orders, [Command::Mount(truck)]);
    }
    g.zoom = g.zoom_for_width(700.);
    g.focus_point([-8500., 0.]);
    let mut mouse = ButtonInput::default();
    g.cursor = Some(g.project([-8500., -60.]));
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, true);
    mouse.clear();
    g.cursor = Some(g.project([-8500., 60.]));
    g.pointer(&mouse, true);
    let slots = g.formation_preview();
    assert_eq!(slots.len(), 2);
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(
        g.notice.contains("Queued formation") && !g.notice.contains(" of "),
        "{}",
        g.notice
    );
    for (truck, point) in &slots {
        assert!(trucks.contains(truck));
        assert!(
            matches!(g.unit(*truck).unwrap().orders.as_slice(),[Command::Pickup(_),Command::Move(p)] if p==point)
        );
    }
    tap(&mut g, &[ShiftLeft, KeyQ]);
    tap(&mut g, &[KeyT]);
    let aim = [-7300., 0.];
    g.target(aim, true, None);
    let mut paired = false;
    for _ in 0..90 * HZ {
        let sim = g.sim.as_mut().unwrap();
        sim.step();
        if !paired && sim.units.iter().filter(|u| u.hitched()).count() == 2 {
            g.sync();
            assert_eq!(g.selected, trucks);
            paired = true;
        }
    }
    g.sync();
    assert!(paired);
    assert_eq!(g.selected, guns);
    for (&gun, &truck) in guns.iter().zip(&trucks) {
        let u = g.unit(gun).unwrap();
        let dest = slots.iter().find(|s| s.0 == truck).unwrap().1;
        assert!(Vec2::from(u.pos).distance(dest.into()) < 30.);
        // The player view deliberately strips the target after a shot.
        let sim = g.sim.as_ref().unwrap();
        let fired = sim.units.iter().find(|u| u.id == gun).unwrap();
        assert_eq!(fired.shot.unwrap().1, aim);
    }
}

#[cfg(test)]
fn supply_queue_fixture() -> (Game, u32, u32) {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let pos = g.map().entries[0][1];
    for id in ["support_truck", "sdf_tremor_cannon"] {
        let card = g
            .deck()
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == id)
            .unwrap();
        assert!(g.order(Order::Buy { card, pos }));
    }
    g.perform(Action::Vote);
    let sim = g.sim.as_mut().unwrap();
    sim.units.retain(|u| u.owner == 0);
    sim.units[0].pos = [-2200., 0.];
    sim.units[1].pos = [-2110., 0.];
    sim.units[1].ammo[0] -= 3;
    let (truck, gun) = (sim.units[0].id, sim.units[1].id);
    g.sync();
    g.selected = vec![gun];
    g.zoom = g.zoom_for_width(480.);
    g.focus_point([-2155., 0.]);
    (g, truck, gun)
}

#[test]
fn shift_click_resupply_between_move_and_departure_keeps_selection_and_plan() {
    for button in [MouseButton::Right, MouseButton::Left] {
        for dispatch_truck in [false, true] {
            let (mut g, truck, gun) = supply_queue_fixture();
            let (actor, target) = if dispatch_truck {
                (truck, gun)
            } else {
                (gun, truck)
            };
            g.selected = vec![actor];
            let before = [-2155., 0.];
            g.target(before, false, None);
            let p = g.project(g.unit(target).unwrap().pos);
            click(&mut g, p, button, true);
            assert_eq!(g.selected, [actor]);
            assert_eq!(
                g.unit(actor).unwrap().orders,
                [Command::Move(before), Command::Resupply(target)],
                "{}",
                g.notice
            );
            assert!(g.notice.contains("Queued resupply"), "{}", g.notice);
            let after = g.unit(actor).unwrap().pos;
            g.target(after, true, None);
            let sim = g.sim.as_mut().unwrap();
            for _ in 0..35 * HZ {
                sim.step();
            }
            assert_eq!(sim.units[0].supply_points, 600);
            let u = sim.units.iter().find(|u| u.id == actor).unwrap();
            assert!(u.orders.is_empty());
            assert_eq!(u.pos, after);
        }
    }
}

#[test]
fn shift_click_resupply_after_a_queued_barrage_does_not_target_the_truck() {
    let (mut g, truck, gun) = supply_queue_fixture();
    let aim = [1200., 0.];
    tap(&mut g, &[ShiftLeft, KeyT]);
    g.target(aim, true, None);
    assert_eq!(g.unit(gun).unwrap().orders, [Command::AttackGround(aim)]);
    let p = g.project(g.unit(truck).unwrap().pos);
    click(&mut g, p, MouseButton::Right, true);
    assert_eq!(
        g.unit(gun).unwrap().orders,
        [Command::AttackGround(aim), Command::Resupply(truck)],
        "{}",
        g.notice
    );
    assert!(g.mode == Mode::Move);
}

#[test]
fn empty_artillery_can_shift_target_a_volley_after_resupply() {
    let (mut g, truck, gun) = supply_queue_fixture();
    let sim = g.sim.as_mut().unwrap();
    sim.units[1].ammo[0] = 0;
    g.sync();
    let p = g.project(g.unit(truck).unwrap().pos);
    click(&mut g, p, MouseButton::Right, true);
    assert_eq!(g.unit(gun).unwrap().orders, [Command::Resupply(truck)]);
    tap(&mut g, &[ShiftLeft, KeyT]);
    assert!(g.mode == Mode::AttackGround, "{}", g.notice);
    let aim = [-150., 0.];
    let (_, origin, _) = g.firing_weapons(true).next().unwrap();
    assert!((29.0..=30.).contains(&Vec2::from(origin).distance(g.unit(truck).unwrap().pos.into())));
    g.target(aim, false, None);
    assert_eq!(
        g.unit(gun).unwrap().orders,
        [Command::Resupply(truck), Command::AttackGround(aim)],
        "{}",
        g.notice
    );
    assert_eq!(g.unit(gun).unwrap().ammo[0], 0);
}

#[test]
fn shift_drag_from_supply_truck_still_expands_the_selection() {
    let (mut g, truck, gun) = supply_queue_fixture();
    let p = g.project(g.unit(truck).unwrap().pos);
    let mut input = ButtonInput::default();
    g.cursor = Some(p - Vec2::splat(4.));
    input.press(MouseButton::Left);
    g.pointer(&input, true);
    input.clear();
    g.cursor = Some(p + Vec2::splat(35.));
    g.pointer(&input, true);
    input.release(MouseButton::Left);
    g.pointer(&input, true);
    assert!(g.selected.contains(&truck) && g.selected.contains(&gun));
    assert!(g.unit(gun).unwrap().orders.is_empty());
}

#[test]
fn refill_button_sends_only_supply_units_and_accepts_shift() {
    for shift in [false, true] {
        let (mut g, truck, gun) = supply_queue_fixture();
        g.selected = vec![truck, gun];
        let action = Action::Command(Command::Refill);
        assert!(!g.toolbar_enabled(action));
        let sim = g.sim.as_mut().unwrap();
        sim.units[0].supply_points = 0;
        g.sync();
        assert!(!g.toolbar_enabled(action));
        let sim = g.sim.as_mut().unwrap();
        let fob = sim.next_id;
        sim.next_id += 1;
        sim.units.push(Unit {
            id: fob,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "support_fob")
                .unwrap(),
            pos: [-2500., 0.],
            hp: 5.,
            morale: 100.,
            supply_points: 16000,
            ..default()
        });
        g.sync();
        let before = [-2250., 0.];
        if shift {
            g.selected = vec![truck];
            g.target(before, false, None);
            g.selected = vec![truck, gun];
        }
        assert_eq!(g.eligible_count(action), 1);
        let button = hud::layout(&g)
            .into_iter()
            .find(|i| i.action == Some(action))
            .unwrap();
        assert!(hud::hit(&g, button.rect.center()) == Some(action));
        click(&mut g, button.rect.center(), MouseButton::Left, shift);
        let u = g.unit(truck).unwrap();
        if shift {
            assert_eq!(u.orders, [Command::Move(before), Command::Refill]);
        } else {
            assert_eq!(u.orders, [Command::Refilling { fob, home: u.pos }]);
        }
        assert!(g.unit(gun).unwrap().orders.is_empty());
    }
}

fn aircraft_and_truck(heli_spent: bool) -> (Game, u32, [u32; 2]) {
    let (mut g, truck, _) = supply_queue_fixture();
    let s = g.sim.as_mut().unwrap();
    let ids = ["vanguard_star_fighter", "vanguard_raven_hunter"].map(|name| {
        let id = s.next_id;
        s.next_id += 1;
        s.units.push(Unit {
            kind: catalog().units.iter().position(|k| k.id == name).unwrap(),
            id,
            hp: 5.,
            morale: 100.,
            flares_spent: heli_spent && name == "vanguard_raven_hunter",
            pos: [-2200., 80.],
            orders: vec![Command::Fast([2000., 80.])],
            ..default()
        });
        id
    });
    g.sync();
    (g, truck, ids)
}

#[test]
fn manual_flares_share_b_without_spending_hull_smoke_or_interrupting_orders() {
    let (mut g, truck, [plane, heli]) = aircraft_and_truck(false);
    g.selected = vec![plane];
    tap(&mut g, &[KeyB]);
    assert!(!g.unit(plane).unwrap().flares_spent);
    assert!(
        !hud::layout(&g)
            .iter()
            .any(|i| i.caption().starts_with("Flares   ·"))
    );
    g.perform(Action::Command(Command::AutoEvade(false)));
    g.selected = vec![truck, plane, heli];
    tap(&mut g, &[KeyB]);
    assert!(g.unit(plane).unwrap().flares_spent);
    assert!(!g.unit(heli).unwrap().flares_spent);
    tap(&mut g, &[KeyB]);
    assert!(g.state().canisters.is_empty());
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.caption() == "Flares   ·   0" && i.action.is_none())
    );

    g.selected = vec![heli];
    g.perform(Action::Command(Command::AutoEvade(false)));
    let ready = hud::layout(&g)
        .into_iter()
        .find(|i| i.caption() == "Flares   ·   1")
        .unwrap();
    assert!(ready.action == Some(Action::Command(Command::Flares)));
    click(&mut g, ready.rect.center(), MouseButton::Left, false);
    assert!(g.unit(heli).unwrap().flares_spent);
    assert_eq!(g.selected, [heli]);
    for id in [plane, heli] {
        assert_eq!(g.unit(id).unwrap().orders, [Command::Fast([2000., 80.])]);
    }
}

#[test]
fn auto_evade_is_on_by_default_and_only_controls_selected_aircraft() {
    let (mut g, truck, ids) = aircraft_and_truck(true);
    let toggle = |g: &mut Game, state: &str| {
        let button = hud::layout(g)
            .into_iter()
            .find(|i| i.caption() == format!("Auto evade · {state}"))
            .expect("aircraft should show automatic evasion status");
        assert!(button.action.is_some());
        assert!(hud::hit(g, button.rect.center()) == button.action);
        click(g, button.rect.center(), MouseButton::Left, false);
    };
    g.selected = vec![truck, ids[0]];
    toggle(&mut g, "ON");
    g.selected.push(ids[1]);
    toggle(&mut g, "MIXED");
    toggle(&mut g, "ON");
    g.selected = vec![ids[1]];
    toggle(&mut g, "OFF");
    assert!(!g.unit(truck).unwrap().auto_smoke_disabled);
    assert!(!g.unit(truck).unwrap().auto_evade_disabled);
    assert!(g.unit(ids[0]).unwrap().auto_evade_disabled);
    assert!(!g.unit(ids[1]).unwrap().auto_evade_disabled);
    assert!(!g.unit(ids[0]).unwrap().flares_spent);
    assert!(g.unit(ids[1]).unwrap().flares_spent);
    for id in ids {
        assert_eq!(g.unit(id).unwrap().orders, [Command::Fast([2000., 80.])]);
    }
}

#[test]
fn auto_smoke_can_be_set_during_deployment_and_survives_battle_start() {
    let mut g = opening();
    let id = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == g.team() && u.has_launcher() && u.present())
        .unwrap()
        .id;
    g.selected = vec![id];
    let button = hud::layout(&g)
        .into_iter()
        .find(|i| i.action == Some(Action::Command(Command::AutoSmoke(false))))
        .unwrap();
    click(&mut g, button.rect.center(), MouseButton::Left, false);
    assert!(g.unit(id).unwrap().auto_smoke_disabled);
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Playing);
    assert!(g.unit(id).unwrap().auto_smoke_disabled);
}

#[test]
fn auto_smoke_switch_defaults_on_and_preserves_individual_vehicle_orders() {
    let (mut g, truck, gun) = supply_queue_fixture();
    g.selected = vec![truck];
    let post = [-2290., 0.];
    g.target(post, false, None);
    let toggle = |g: &mut Game, state: &str| {
        let button = hud::layout(g)
            .into_iter()
            .find(|i| i.caption() == format!("Auto smoke · {state}"))
            .expect("selected vehicle should show automatic smoke status");
        assert!(button.action.is_some());
        assert!(hud::hit(g, button.rect.center()) == button.action);
        click(g, button.rect.center(), MouseButton::Left, false);
    };
    toggle(&mut g, "ON");
    assert!(g.state().canisters.is_empty());
    tap(&mut g, &[KeyB]);
    assert_eq!(g.state().canisters.len(), 3);
    toggle(&mut g, "OFF");
    toggle(&mut g, "ON");
    g.selected.push(gun);
    toggle(&mut g, "MIXED");
    assert!(!g.unit(truck).unwrap().auto_smoke_disabled);
    assert!(!g.unit(gun).unwrap().auto_smoke_disabled);
    toggle(&mut g, "ON");
    assert!(g.unit(truck).unwrap().auto_smoke_disabled);
    assert!(g.unit(gun).unwrap().auto_smoke_disabled);
    assert_eq!(g.unit(truck).unwrap().orders, [Command::Move(post)]);
    assert!(g.unit(gun).unwrap().orders.is_empty());
    assert_eq!(g.state().canisters.len(), 3);
}

#[test]
fn auto_refill_toggle_works_without_a_base_and_preserves_the_route() {
    let (mut g, truck, gun) = supply_queue_fixture();
    g.selected = vec![truck];
    let post = [-2290., 0.];
    g.target(post, false, None);
    g.selected.push(gun);
    for enabled in [true, false] {
        let action = Action::Command(Command::AutoRefill(enabled));
        assert_eq!(g.eligible_count(action), 1);
        let button = hud::layout(&g)
            .into_iter()
            .find(|i| i.action == Some(action))
            .unwrap();
        assert!(hud::hit(&g, button.rect.center()) == Some(action));
        click(&mut g, button.rect.center(), MouseButton::Left, false);
        assert_eq!(g.unit(truck).unwrap().auto_refill, enabled);
        assert_eq!(g.unit(truck).unwrap().orders, [Command::Move(post)]);
        assert!(!g.unit(gun).unwrap().auto_refill);
    }
}
