use super::*;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};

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
        !active && self.action != Action::Scrub
            || matches!(
                self.action,
                Action::Menu
                    | Action::Reset
                    | Action::Vote
                    | Action::ClearWave
                    | Action::ConfirmWave
            )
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

pub(super) fn highlight(
    g: &Game,
    items: &mut [Item],
    buttons: &ButtonInput<MouseButton>,
) -> SystemCursorIcon {
    use SystemCursorIcon::{Crosshair, Default, Grabbing, NotAllowed, Pointer};
    let Some(p) = g.cursor else { return Default };
    if g.gestures
        .ui_press
        .is_some_and(|target| target.action == Action::Scrub)
    {
        return Grabbing;
    }
    let active = g.can_order();
    let replay =
        g.history.cursor.is_some() && !g.confirm && !g.options && g.guide.is_none() && !g.airwing;
    let field = active && !panel_at(g, p);
    if (field || replay) && buttons.pressed(MouseButton::Middle) {
        return Grabbing;
    }
    if g.drag.is_some() || g.order_in_progress() {
        return Crosshair;
    }
    let hovered = index(items, p, field).map(|i| &mut items[i]);
    if let Some(pressed) = g.gestures.ui_press
        && hovered.as_deref().and_then(target) != Some(pressed)
    {
        return NotAllowed;
    }
    if let Some(item) = hovered {
        let Some(control) = target(item) else {
            return NotAllowed;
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
        item.fill = match (item.fill, down) {
            (GOLD, false) => 0xffdaa2,
            (GOLD, true) => 0xe3a14d,
            (CLEAR, false) if !field && control.action != Action::Scrub => SELECTED,
            (CLEAR, true) if !field && control.action != Action::Scrub => NAVY,
            (RAISED | NAVY | INK | SELECTED, false) => 0x355364,
            (RAISED | NAVY | INK | SELECTED, true) => 0x142733,
            (other, _) => other,
        };
        return Pointer;
    }
    if field && (g.placing() || g.mode != Mode::Move) || active && mini(g).contains(p) {
        return Crosshair;
    }
    if replay && mini(g).contains(p) {
        return Pointer;
    }
    Default
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Pointer<'w, 's> {
    buttons: Res<'w, ButtonInput<MouseButton>>,
    window: Query<'w, 's, (Entity, Option<&'static CursorIcon>), With<PrimaryWindow>>,
}

impl Pointer<'_, '_> {
    pub(super) fn present(&self, g: &Game, items: &mut [Item], commands: &mut Commands) {
        let cursor = CursorIcon::from(highlight(g, items, &self.buttons));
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
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Pointer);
        g.cursor = Some(g.field_rect().center());
        mouse.press(MouseButton::Middle);
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Grabbing);
        g.perform(Action::Menu);
        g.cursor = Some(mini(&g).center());
        assert_eq!(cursor(&g, &mouse), SystemCursorIcon::Default);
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
            SystemCursorIcon::Pointer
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
            SystemCursorIcon::NotAllowed
        );
        g.perform(Action::Menu);
        assert_eq!(
            highlight(&g, &mut layout(&g), &mouse),
            SystemCursorIcon::Default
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
