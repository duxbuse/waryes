use super::*;
mod cursors;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};
use cursors::Glyph;
pub(super) use cursors::OrderCursors;

/// Include bounds as well as the action. Two buttons can open the same screen.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Target {
    pub action: Action,
    rect: Rect,
}

impl Target {
    /// Tactical controls stay immediate. Menus and consequential changes
    /// let the player drag off the button to cancel before committing.
    pub(crate) fn confirm_on_release(self, active: bool) -> bool {
        !active && !matches!(self.action, Action::Scrub | Action::Inspect)
            || matches!(self.action, Action::Menu | Action::Reset | Action::Vote)
    }
}

fn target(item: &Item) -> Option<Target> {
    item.action.map(|action| Target {
        action,
        rect: item.rect,
    })
}

/// Use the same topmost hit for rendering and dispatch. Only extend small
/// panel buttons into empty gutters. A visible control always wins.
fn index(items: &[Item], p: Vec2, field: bool) -> Option<usize> {
    let mut near = None;
    let mut best = f32::INFINITY;
    for (i, item) in items.iter().enumerate().rev() {
        if item.action.is_none() && !item.disabled {
            continue;
        }
        let r = item.rect;
        if r.contains(p) {
            return Some(i);
        }
        if field || r.size().min_element() >= 32. || !r.inflate(3.).contains(p) {
            continue;
        }
        let distance = p.distance_squared(p.clamp(r.min, r.max));
        if distance < best {
            best = distance;
            near = Some(i);
        }
    }
    near
}

pub(super) fn pick(items: &[Item], p: Vec2, field: bool) -> Option<Target> {
    target(&items[index(items, p, field)?])
}

/// A contact from this frame's filtered player view. Only a valid attack
/// receives the hostile outline. All other highlighted units are friendly.
#[derive(Resource, Default)]
pub(crate) struct FieldHover(pub Option<(u32, bool)>);

#[derive(Debug, PartialEq)]
pub(super) struct Hover {
    system: SystemCursorIcon,
    order: Option<Glyph>,
    unit: Option<(u32, bool)>,
}

impl From<SystemCursorIcon> for Hover {
    fn from(system: SystemCursorIcon) -> Self {
        Self {
            system,
            order: None,
            unit: None,
        }
    }
}

fn field_hover(g: &Game, p: Vec2, hit: Option<Action>) -> Hover {
    use SystemCursorIcon::{Crosshair, Default, Pointer};
    let mut hover: Hover = if hit.is_some() {
        Pointer
    } else if g.choosing_destination() {
        Crosshair
    } else {
        Default
    }
    .into();
    if g.placing() || g.sight.is_some() || g.contours.is_some() {
        return hover;
    }
    let Ok((pos, contact)) = g.pointer_target(p, hit) else {
        return hover;
    };
    if let Some(id) = contact
        && let Some(unit) = g.unit(id)
        && unit.team == g.team()
    {
        hover.unit = Some((id, false));
        if g.can_undeploy(id) {
            hover.order = Some(Glyph::Sell);
            return hover;
        }
    }
    if g.selected.is_empty() {
        return hover;
    }
    let command = g.point_command(pos, contact);
    hover.order = Some(match command {
        Ok(action) if g.can_issue_point(action) => {
            if let Command::Attack(id) = action {
                hover.unit = Some((id, true));
            }
            Glyph::for_order(action)
        }
        _ => Glyph::Blocked,
    });
    hover
}

pub(super) fn highlight(g: &Game, items: &mut [Item], buttons: &ButtonInput<MouseButton>) -> Hover {
    use SystemCursorIcon::{Crosshair, Default, Grabbing, NotAllowed, Pointer};
    let Some(p) = g.cursor else {
        return Default.into();
    };
    if g.gestures
        .ui_press
        .is_some_and(|target| target.action == Action::Scrub)
    {
        return Grabbing.into();
    }
    let active = g.can_order();
    let replay =
        g.history.cursor.is_some() && !g.confirm && !g.options && g.guide.is_none() && !g.airwing;
    let field = active && !panel_at(g, p);
    if (field || replay) && buttons.pressed(MouseButton::Middle) {
        return Grabbing.into();
    }
    if g.drag.is_some() || g.order_in_progress() {
        return Crosshair.into();
    }
    let hovered = index(items, p, field).map(|i| &mut items[i]);
    if let Some(pressed) = g.gestures.ui_press
        && hovered.as_deref().and_then(target) != Some(pressed)
    {
        if matches!(pressed.action, Action::Armoury(armoury::Edit::Choice(_)))
            && armoury::deck_drop(g, p)
        {
            return Grabbing.into();
        }
        return NotAllowed.into();
    }
    if let Some(item) = hovered {
        if item.disabled {
            return NotAllowed.into();
        }
        let Some(control) = target(item) else {
            return NotAllowed.into();
        };
        let down = if control.confirm_on_release(active) {
            g.gestures.ui_press.is_some()
        } else {
            buttons.pressed(MouseButton::Left)
        };
        // Keep selected gold, team colours and alert colours legible. A
        // narrow outer edge keeps the original text and hit geometry.
        item.edge = if down || item.edge == GOLD {
            GOLD
        } else {
            IVORY
        };
        if matches!(
            control.action,
            Action::Armoury(armoury::Edit::Formation(_) | armoury::Edit::Vacancy(_))
        ) {
            // Keep the mesh under the pointer visible through its hit target.
            return Pointer.into();
        }
        item.fill = match (item.fill, down) {
            (GOLD, false) => 0xffdaa2,
            (GOLD, true) => 0xe3a14d,
            (CLEAR, false) if !field && control.action != Action::Scrub => SELECTED,
            (CLEAR, true) if !field && control.action != Action::Scrub => NAVY,
            (RAISED | NAVY | INK | SELECTED, false) => 0x355364,
            (RAISED | NAVY | INK | SELECTED, true) => 0x142733,
            (other, _) => other,
        };
        if field && matches!(control.action, Action::Select(_) | Action::Target(_)) {
            return field_hover(g, p, Some(control.action));
        }
        return Pointer.into();
    }
    if field {
        return field_hover(g, p, None);
    }
    if active && mini(g).contains(p) {
        return Crosshair.into();
    }
    if replay && mini(g).contains(p) {
        return Pointer.into();
    }
    Default.into()
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Pointer<'w, 's> {
    buttons: Res<'w, ButtonInput<MouseButton>>,
    hover: ResMut<'w, FieldHover>,
    window: Query<'w, 's, (Entity, Option<&'static CursorIcon>), With<PrimaryWindow>>,
}

impl Pointer<'_, '_> {
    pub(super) fn present(
        &mut self,
        g: &Game,
        items: &mut [Item],
        cursors: &OrderCursors,
        commands: &mut Commands,
    ) {
        let hover = highlight(g, items, &self.buttons);
        self.hover.0 = hover.unit;
        let cursor = match hover.order {
            Some(glyph) => cursors.icon(glyph),
            None => CursorIcon::from(hover.system),
        };
        if let Ok((window, old)) = self.window.single()
            && old != Some(&cursor)
        {
            commands.entity(window).insert(cursor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_field(actor: &str, target: &str) -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        let unit = |id, name: &str, x| {
            let kind = catalog()
                .units
                .iter()
                .position(|unit| unit.id == name)
                .unwrap();
            isle_rules::Unit {
                id,
                kind,
                pos: [x, 0.],
                hp: 5.,
                morale: 100.,
                ammo: catalog().units[kind]
                    .weapons
                    .iter()
                    .map(|w| w.ammo)
                    .collect(),
                ..default()
            }
        };
        g.view.state.units = vec![unit(1, actor, -2200.), unit(2, target, -2110.)];
        g.selected = vec![1];
        g.zoom = g.zoom_for_width(480.);
        g.focus_point([-2155., 0.]);
        g.cursor = Some(g.project(g.view.state.units[1].pos));
        g
    }

    fn idle(g: &Game) -> Hover {
        highlight(g, &mut layout(g), &ButtonInput::default())
    }

    #[test]
    fn selection_previews_the_move_order_before_the_press() {
        let mut g = on_field("sdf_bastion_mbt", "sdf_transport_truck");
        g.cursor = Some(g.project([-2155., 0.]));
        for (mode, glyph) in [
            (Mode::Move, Glyph::Move),
            (Mode::Fast, Glyph::Fast),
            (Mode::Reverse, Glyph::Reverse),
            (Mode::AttackGround, Glyph::FireGround),
        ] {
            g.mode = mode;
            assert_eq!(idle(&g).order, Some(glyph));
        }
        assert!(g.view.state.units[0].orders.is_empty());
        g.selected.clear();
        assert_eq!(idle(&g).order, None);
    }

    #[test]
    fn roof_under_pointer_offers_cover_only_to_the_squad() {
        let mut g = on_field("sdf_trooper", "sdf_transport_truck");
        let roof = g.map().buildings[0].pos;
        g.focus_point(roof);
        g.cursor = Some(g.project(roof));
        assert_eq!(idle(&g).order, Some(Glyph::Garrison));
        g.selected = vec![2];
        assert_eq!(idle(&g).order, Some(Glyph::Move));
    }

    #[test]
    fn boarding_and_resupply_work_on_vehicles_and_labels() {
        let mut g = on_field("sdf_trooper", "sdf_transport_truck");
        assert_eq!(idle(&g).order, Some(Glyph::Board));
        assert_eq!(idle(&g).unit, Some((2, false)));
        let label = layout(&g)
            .into_iter()
            .find(|item| item.action == Some(Action::Select(2)))
            .unwrap();
        g.cursor = Some(label.rect.center());
        assert_eq!(idle(&g).order, Some(Glyph::Board));
        let mut g = on_field("sdf_bastion_mbt", "support_truck");
        assert_eq!(idle(&g).order, Some(Glyph::Blocked));
        g.view.state.units[1].supply_points = 10;
        assert_eq!(idle(&g).order, Some(Glyph::Resupply));
    }

    #[test]
    fn hostile_hover_requires_a_valid_attack_and_ends_on_contact_loss() {
        let mut g = on_field("sdf_bastion_mbt", "sdf_bastion_mbt");
        g.view.state.units[1].team = 1;
        g.view.state.units[1].owner = 1;
        assert_eq!(idle(&g).order, Some(Glyph::Attack));
        assert_eq!(idle(&g).unit, Some((2, true)));
        g.view.state.units[0].ammo.fill(0);
        assert_eq!(idle(&g).order, Some(Glyph::Blocked));
        assert_eq!(idle(&g).unit, None);
        g.view.state.units.pop();
        assert_eq!(idle(&g).unit, None);
        assert_eq!(idle(&g).order, Some(Glyph::Move));
    }

    #[test]
    fn replay_cursor_matches_camera_controls_and_modal_panels() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        let mut mouse = ButtonInput::default();
        let cursor =
            |g: &Game, buttons: &ButtonInput<MouseButton>| highlight(g, &mut layout(g), buttons);
        g.cursor = Some(mini(&g).center());
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Pointer.into());
        g.cursor = Some(g.field_rect().center());
        mouse.press(MouseButton::Middle);
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Grabbing.into());
        g.perform(Action::Menu);
        g.cursor = Some(mini(&g).center());
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Default.into());
    }

    #[test]
    fn only_the_top_control_changes_and_hover_never_looks_selected() {
        let mut g = Game {
            cursor: Some(Vec2::splat(20.)),
            ..default()
        };
        let mut l = Layout::default();
        l.small([0., 0., 90., 40.], "Under", Action::Setup, true);
        l.small([5., 5., 80., 30.], "Top", Action::Editor, false);
        assert_eq!(
            highlight(&g, &mut l.0, &ButtonInput::default()),
            SystemCursorIcon::Pointer.into()
        );
        assert_eq!(l.0[0].fill, GOLD);
        assert_ne!(l.0[1].fill, RAISED);
        assert_ne!(l.0[1].fill, GOLD);
        let hover = l.0[1].fill;
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        let mut pressed = Layout::default();
        pressed.small([5., 5., 80., 30.], "Top", Action::Editor, false);
        g.gestures.ui_press = target(&pressed.0[0]);
        highlight(&g, &mut pressed.0, &mouse);
        assert_ne!(pressed.0[0].fill, hover);
        // Releasing outside or using Escape disarms a pending click even if
        // the physical button remains down while the cursor returns.
        g.gestures.ui_press = None;
        let mut cancelled = Layout::default();
        cancelled.small([5., 5., 80., 30.], "Top", Action::Editor, false);
        highlight(&g, &mut cancelled.0, &mouse);
        assert_eq!(cancelled.0[0].fill, hover);
    }

    #[test]
    fn opening_an_overlay_also_hides_the_disabled_cursor_behind_it() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let mut items = layout(&g);
        let empty = items
            .iter()
            .find(|i| i.disabled && i.content.contains("Dig in"))
            .unwrap();
        g.cursor = Some(empty.rect.center());
        let mouse = ButtonInput::default();
        assert_eq!(
            highlight(&g, &mut items, &mouse),
            SystemCursorIcon::NotAllowed.into()
        );
        g.perform(Action::Menu);
        assert_eq!(
            highlight(&g, &mut layout(&g), &mouse),
            SystemCursorIcon::Default.into()
        );
    }
}

#[test]
fn flat_menu_rows_highlight_without_obscuring_their_label() {
    let mut game = Game::default();
    let mut items = Layout::default();
    items
        .text([10., 10., 120., 30.], "Armoury", 14., IVORY, CLEAR)
        .action = Some(Action::Editor);
    game.cursor = Some(items.0[0].rect.center());
    highlight(&game, &mut items.0, &ButtonInput::default());
    assert_ne!(items.0[0].fill, CLEAR);
    assert_eq!(items.0[0].ink, IVORY);
}
