use super::*;
use MouseButton::Left;

fn button(g: &Game, action: Action) -> Rect {
    hud::layout(g)
        .into_iter()
        .find(|i| i.action == Some(action))
        .expect("missing control")
        .rect
}

#[test]
fn menu_press_can_be_cancelled_without_triggering_a_different_control() {
    let mut g = Game::default();
    let home = button(&g, Action::Setup).center();
    let background = g.size * vec2(0.9, 0.4);
    let mut mouse = ButtonInput::default();
    for target in [
        Some(button(&g, Action::Exit).center()),
        Some(background),
        None,
        Some(home),
    ] {
        g.cursor = Some(home);
        mouse.press(Left);
        assert!(g.pointer(&mouse, false).is_none());
        mouse.clear();
        mouse.release(Left);
        g.cursor = target;
        assert!(g.pointer(&mouse, false) == (target == Some(home)).then_some(Action::Setup));
        mouse.clear();
    }
}

#[test]
fn armoury_returns_to_the_screen_that_opened_it_with_lobby_choices_intact() {
    let mut g = Game::default();
    let click = |g: &mut Game, action| {
        g.cursor = Some(button(g, action).center());
        let mut mouse = ButtonInput::default();
        mouse.press(Left);
        mouse.release(Left);
        let picked = g.pointer(&mouse, false).expect("button is clickable");
        assert!(picked == action);
        g.perform(picked);
    };
    click(&mut g, Action::Setup);
    click(&mut g, Action::Board(2));
    click(&mut g, Action::ToggleCpu(0, 0));
    click(&mut g, Action::PrimaryFriend);
    click(&mut g, Action::SwitchTeam);
    click(&mut g, Action::Editor);
    g.armoury.change(Edit::Select(2)).unwrap();
    click(&mut g, Action::Back);
    assert!(g.room == Room::Setup);
    assert_eq!((g.map_id(), g.lobby_team(), g.armoury.selected), (2, 1, 2));
    assert!(g.primary_friend && g.extra[0][0].kind == SeatKind::Cpu);

    click(&mut g, Action::Editor);
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    let back = g.keyboard(&keys).unwrap();
    g.perform(back);
    assert!(g.room == Room::Setup);
    click(&mut g, Action::Back);
    click(&mut g, Action::Editor);
    click(&mut g, Action::Back);
    assert!(g.room == Room::Home);
}

#[test]
fn dropping_on_a_muster_formation_adds_a_card_and_does_not_replace_the_target() {
    let mut g = Game::default();
    g.perform(Action::Editor);
    g.armoury.change(Edit::Select(0)).unwrap();
    g.armoury.change(Edit::New).unwrap();
    g.armoury.change(Edit::Add).unwrap();
    let first = g.armoury.muster.formations()[0].clone();
    let source = hud::layout(&g)
        .into_iter()
        .find_map(|item| match item.action {
            Some(Action::Armoury(Edit::Choice(i))) => Some((i, item.rect.center())),
            _ => None,
        })
        .unwrap();
    let target = button(&g, Action::Armoury(Edit::Formation(0))).center();
    for cancel in [true, false] {
        let mut mouse = ButtonInput::default();
        g.cursor = Some(source.1);
        mouse.press(Left);
        assert!(g.pointer(&mouse, false).is_none());
        mouse.clear();
        g.cursor = Some(target);
        if cancel {
            mouse.press(MouseButton::Right);
        }
        mouse.release(Left);
        let action = g.pointer(&mouse, false);
        if cancel {
            assert!(action.is_none());
            assert_eq!(g.armoury.muster.formations(), std::slice::from_ref(&first));
        } else {
            assert!(action == Some(Action::Armoury(Edit::DropCard(source.0))));
            g.armoury.change(Edit::DropCard(source.0)).unwrap();
        }
    }
    assert_eq!(g.armoury.muster.formations().len(), 2);
    g.armoury.muster.formations()[0].check_same_arrival(&first);
    for time in [1., 1.2] {
        let mut mouse = ButtonInput::default();
        mouse.press(Left);
        mouse.release(Left);
        let Some(Action::Armoury(edit)) = g.pointer(&mouse, false) else {
            panic!("the first formation should still be selectable");
        };
        let action = g.armoury.click(edit, time);
        g.armoury.change(action).unwrap();
    }
    assert_eq!(g.armoury.muster_focus(), Some(0));
}

#[test]
fn escape_disarms_a_pending_click_before_closing_the_current_overlay() {
    let mut g = Game::default();
    g.perform(Action::Settings);
    g.cursor = Some(button(&g, Action::Adjust(crate::settings::RESET, 1)).center());
    let mut mouse = ButtonInput::default();
    mouse.press(Left);
    assert!(g.pointer(&mouse, false).is_none());
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    assert!(g.keyboard(&keys).is_none());
    mouse.clear();
    mouse.release(Left);
    assert!(g.pointer(&mouse, false).is_none());
    assert!(g.options);
}

#[test]
fn empty_selection_and_out_of_stock_cards_offer_no_dead_clicks() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Roster);
    let card = g.cards()[0];
    let center = button(&g, Action::Card(card)).center();
    g.view.state.remaining[0][card] = 0;
    assert!(hud::hit(&g, center).is_none());
    assert!(
        !hud::layout(&g)
            .iter()
            .any(|item| matches!(item.action, Some(Action::Mode(_) | Action::Command(_))))
    );
}

#[test]
fn small_category_buttons_accept_the_nearer_half_of_the_gap() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Roster);
    let r = button(&g, Action::Category(0));
    for (offset, category) in [(1., 0), (2., 1)] {
        assert!(
            hud::hit(&g, vec2(r.max.x + offset, r.center().y)) == Some(Action::Category(category))
        );
    }
}

#[test]
fn escape_drops_an_uncommitted_order_without_opening_the_menu() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.selected.truncate(1);
    let id = g.selected[0];
    let mut mouse = ButtonInput::default();
    g.cursor = Some(g.field_rect().center());
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(g.order_in_progress());
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    assert!(g.keyboard(&keys).is_none());
    assert!(!g.order_in_progress());
    mouse.clear();
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    assert!(g.unit(id).unwrap().orders.is_empty());
}

#[test]
fn a_rejected_card_preserves_the_active_placement() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let first = g.cards()[0];
    g.perform(Action::Card(first));
    assert_eq!(g.buying, Some(first));
    g.view.state.credits[0] = 0;
    g.perform(Action::Card(g.cards()[1]));
    assert!(g.notice.contains("funds"));
    assert_eq!(g.buying, Some(first));
}

#[test]
fn a_quick_click_works_in_one_update_and_right_click_cancels_a_held_button() {
    let mut g = Game::default();
    g.cursor = Some(button(&g, Action::Setup).center());
    let mut mouse = ButtonInput::default();
    mouse.press(Left);
    mouse.release(Left);
    assert!(g.pointer(&mouse, false) == Some(Action::Setup));
    mouse.clear();
    mouse.press(Left);
    assert!(g.pointer(&mouse, false).is_none());
    mouse.clear();
    mouse.press(MouseButton::Right);
    assert!(g.pointer(&mouse, false).is_none());
    mouse.clear();
    mouse.release(Left);
    assert!(g.pointer(&mouse, false).is_none());
}

#[test]
fn escape_restores_the_selection_from_before_a_drag() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let old = g.selected.clone();
    // The opening camera can put a deployed unit in the middle of the screen.
    let p = g.field_rect().center() - Vec2::Y * 96.;
    assert!(g.waypoint(p).is_none() && hud::hit(&g, p).is_none());
    let mut mouse = ButtonInput::default();
    g.cursor = Some(p);
    mouse.press(Left);
    g.pointer(&mouse, false);
    assert!(g.selected.is_empty());
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    assert!(g.keyboard(&keys).is_none());
    assert!(g.drag.is_none());
    assert_eq!(g.selected, old);
}

#[test]
fn escape_tucks_away_the_cards_after_cancelling_placement() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Roster);
    g.perform(Action::Card(g.cards()[0]));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    assert!(g.keyboard(&keys).is_none());
    assert!(!g.placing() && g.roster_open);
    let second = g.keyboard(&keys).unwrap();
    assert!(second == Action::Roster);
    g.perform(second);
    assert!(!g.roster_open && !g.confirm);
    assert!(g.keyboard(&keys) == Some(Action::Menu));
}
