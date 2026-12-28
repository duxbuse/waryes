use super::*;
use bevy::{ecs::system::SystemState, input::mouse::MouseScrollUnit};

fn scene() -> (Game, World, SystemState<Controls<'static>>) {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(3200.);
    g.focus = Vec2::ZERO;
    g.settings.scroll = 50;
    g.settings.edge = 50;
    g.cursor = Some(g.field_rect().center() + vec2(151., -85.));
    let mut w = World::new();
    w.init_resource::<ButtonInput<KeyCode>>();
    w.init_resource::<ButtonInput<MouseButton>>();
    w.init_resource::<AccumulatedMouseMotion>();
    w.init_resource::<AccumulatedMouseScroll>();
    w.init_resource::<UiScale>();
    let controls = SystemState::new(&mut w);
    (g, w, controls)
}

fn first_formation(g: &Game) -> Rect {
    hud::layout(g)
        .into_iter()
        .find(|item| item.action == Some(Action::Armoury(Edit::Formation(0))))
        .expect("first Muster formation")
        .rect
}

#[test]
fn scrolling_muster_magnifies_the_formation_under_the_pointer() {
    for pane in [Edit::Build, Edit::Cards] {
        let inputs = [(MouseScrollUnit::Line, 1.), (MouseScrollUnit::Pixel, 100.)];
        let [wheel, trackpad] = inputs.map(|(unit, amount)| {
            let (mut g, mut w, mut controls) = scene();
            g.perform(Action::Editor);
            g.armoury.change(pane).unwrap();
            let field_view = (g.zoom, g.focus);
            let before = first_formation(&g);
            let cursor = before.center();
            g.cursor = Some(cursor);
            *w.resource_mut::<AccumulatedMouseScroll>() = AccumulatedMouseScroll {
                unit,
                delta: Vec2::Y * amount,
            };
            g.camera(&controls.get(&w).unwrap(), 0.2);
            let after = first_formation(&g);
            assert!(after.width() > before.width());
            assert!(after.center().distance(cursor) < 0.01);
            assert!(hud::hit(&g, cursor) == Some(Action::Armoury(Edit::Formation(0))));
            assert_eq!((g.zoom, g.focus), field_view);
            after
        });
        assert_eq!(wheel, trackpad);
    }
}

#[test]
fn muster_ignores_scrolling_outside_the_yard_while_dragging_or_renaming() {
    let (mut g, mut w, mut controls) = scene();
    g.perform(Action::Editor);
    let before = first_formation(&g);
    w.resource_mut::<AccumulatedMouseScroll>().delta = Vec2::Y;
    g.cursor = Some(Vec2::ZERO);
    g.camera(&controls.get(&w).unwrap(), 0.2);
    assert_eq!(first_formation(&g), before);

    g.cursor = Some(before.center());
    w.resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    w.resource_mut::<ButtonInput<MouseButton>>().clear();
    g.camera(&controls.get(&w).unwrap(), 0.2);
    assert_eq!(first_formation(&g), before);

    w.insert_resource(ButtonInput::<MouseButton>::default());
    g.armoury.change(Edit::Rename).unwrap();
    g.camera(&controls.get(&w).unwrap(), 0.2);
    g.armoury.change(Edit::Cancel).unwrap();
    assert_eq!(first_formation(&g), before);
}

#[test]
fn scroll_respects_pixel_units_keeps_its_anchor_and_settles() {
    for hz in [30, 60, 144] {
        for (unit, amount) in [(MouseScrollUnit::Line, 1.), (MouseScrollUnit::Pixel, 100.)] {
            let (mut g, mut w, mut controls) = scene();
            let old = g.zoom;
            let target = old * 0.13_f32.exp();
            let cursor = g.cursor.unwrap();
            let ground = g.ground(cursor);
            *w.resource_mut::<AccumulatedMouseScroll>() = AccumulatedMouseScroll {
                unit,
                delta: Vec2::Y * amount,
            };
            for n in 0..hz / 5 {
                g.camera(&controls.get(&w).unwrap(), 1. / hz as f32);
                if n == 0 {
                    assert!(
                        g.zoom > old && g.zoom < target,
                        "first step {}",
                        g.zoom / old
                    );
                    w.resource_mut::<AccumulatedMouseScroll>().delta = Vec2::ZERO;
                    g.cursor = Some(cursor - vec2(92., 28.));
                }
                assert!(g.project(ground).distance(cursor) < 0.06);
            }
            assert!((g.zoom - target).abs() < 0.0001);
        }
    }
}

#[test]
fn pan_speed_in_screen_pixels_is_uniform_and_stops_on_release() {
    for width in [480., 16_000.] {
        let (mut g, mut w, mut controls) = scene();
        g.zoom = g.zoom_for_width(width);
        let mut distances = vec![];
        for key in [KeyCode::ArrowRight, KeyCode::ArrowDown] {
            g.focus = Vec2::ZERO;
            let start = g.project([0., 0.]);
            w.resource_mut::<ButtonInput<KeyCode>>().press(key);
            g.camera(&controls.get(&w).unwrap(), 1. / 60.);
            let end = g.project([0., 0.]);
            distances.push(start.distance(end));
            w.resource_mut::<ButtonInput<KeyCode>>().release(key);
            g.camera(&controls.get(&w).unwrap(), 1. / 60.);
            assert_eq!(end, g.project([0., 0.]));
        }
        assert!((distances[0] - distances[1]).abs() < 0.001, "{distances:?}");
    }
}

#[test]
fn middle_drag_at_window_edge_tracks_pointer_without_extra_scroll() {
    let (mut g, mut w, mut controls) = scene();
    g.cursor = Some(vec2(2., 4.));
    w.resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    let delta = vec2(-18., 7.);
    w.resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Middle);
    w.resource_mut::<AccumulatedMouseMotion>().delta = delta * 1.5;
    w.resource_mut::<UiScale>().0 = 1.5;
    let start = g.project([0., 0.]);
    g.camera(&controls.get(&w).unwrap(), 1. / 60.);
    assert!(g.project([0., 0.]).distance(start + delta) < 0.001);
}

#[test]
fn a_trackpad_swipe_turns_one_roster_page_without_zooming() {
    let (mut g, mut w, mut controls) = scene();
    g.cursor = Some(hud::roster_area(&g).center());
    let old = g.zoom;
    *w.resource_mut::<AccumulatedMouseScroll>() = AccumulatedMouseScroll {
        unit: MouseScrollUnit::Pixel,
        delta: -Vec2::Y * 25.,
    };
    for expected in [0, 0, 0, 1] {
        g.camera(&controls.get(&w).unwrap(), 1. / 120.);
        assert_eq!(g.page, expected);
        assert_eq!(g.zoom, old);
    }
}

#[test]
fn fresh_clicks_and_explicit_camera_actions_stop_a_wheel_gesture() {
    for action in [
        None,
        Some(Action::ResetView),
        Some(Action::Inspect),
        Some(Action::Focus([100., 100.])),
        Some(Action::Zoom(0.9)),
    ] {
        let (mut g, mut w, mut controls) = scene();
        w.resource_mut::<AccumulatedMouseScroll>().delta = Vec2::Y;
        g.camera(&controls.get(&w).unwrap(), 1. / 120.);
        w.resource_mut::<AccumulatedMouseScroll>().delta = Vec2::ZERO;
        if let Some(a) = action {
            g.perform(a);
        } else {
            let mut buttons = w.resource_mut::<ButtonInput<MouseButton>>();
            buttons.press(MouseButton::Right);
            buttons.release(MouseButton::Right);
        }
        let intended = (g.focus, g.zoom);
        g.camera(&controls.get(&w).unwrap(), 1. / 60.);
        assert_eq!(intended, (g.focus, g.zoom));
        assert!(g.gestures.zoom.is_none());
    }
}

#[test]
fn repeated_inputs_accumulate_and_reverse_without_drift() {
    let (mut g, mut w, mut controls) = scene();
    let old = g.zoom;
    for direction in [1., -1.] {
        for step in 0..30 {
            let lines = if step < 4 { direction } else { 0. };
            w.resource_mut::<AccumulatedMouseScroll>().delta = Vec2::Y * lines;
            g.camera(&controls.get(&w).unwrap(), 1. / 144.);
        }
        let expected = if direction > 0. {
            old * (0.13_f32 * 4.).exp()
        } else {
            old
        };
        assert!((g.zoom - expected).abs() < 0.0001);
        assert!(g.gestures.zoom.is_none());
    }
    assert!(g.focus.length() < 0.00001);
}

#[test]
fn approaching_each_window_edge_scrolls_until_the_mouse_leaves() {
    let (mut g, w, mut controls) = scene();
    let c = controls.get(&w).unwrap();
    for direction in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        g.focus = Vec2::ZERO;
        g.cursor = Some(g.size * 0.5 + direction * (g.size * 0.5 - 12.));
        g.camera(&c, 1. / 60.);
        assert!(g.focus.dot(direction) > 0., "no pan toward {direction}");
        let first = g.focus;
        g.camera(&c, 1. / 60.);
        assert_eq!(g.focus, first * 2.);
        g.cursor = None;
        g.camera(&c, 1. / 60.);
        assert_eq!(g.focus, first * 2.);
    }
    g.settings.edge = 0;
    g.cursor = Some(Vec2::ZERO);
    let focus = g.focus;
    g.camera(&c, 1. / 60.);
    assert_eq!(g.focus, focus);
}

#[test]
fn edge_pan_ramps_and_never_accelerates_at_corners() {
    let size = vec2(1280., 720.);
    assert_eq!(camera::edge_direction(vec2(19., 200.), size), Vec2::ZERO);
    assert_eq!(
        camera::edge_direction(vec2(11., 200.), size),
        -0.5 * Vec2::X
    );
    assert_eq!(camera::edge_direction(vec2(3., 200.), size), -Vec2::X);
    assert_eq!(camera::edge_direction(vec2(0., 200.), size), -Vec2::X);
    assert!((camera::edge_direction(size, size).length() - 1.).abs() < 0.001);
}

#[test]
fn scrolling_reinforcements_never_changes_a_page_out_of_view() {
    let (mut g, mut w, mut controls) = scene();
    g.perform(Action::Vote);
    g.cursor = Some(hud::roster_area(&g).center());
    let previous_zoom = g.zoom;
    w.resource_mut::<AccumulatedMouseScroll>().delta = -Vec2::Y;
    g.camera(&controls.get(&w).unwrap(), 1. / 60.);
    assert_eq!(g.zoom, previous_zoom);
    assert_eq!(g.page, 1);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| matches!(i.action, Some(Action::Card(_))))
    );
}

#[test]
fn middle_drag_orbits_the_same_point_at_the_same_scale_and_preserves_picking() {
    let (mut g, mut w, mut controls) = scene();
    g.zoom = g.zoom_for_width(700.);
    let center = [-2200., 0.];
    g.focus_point(center);
    let span = g.span();
    g.cursor = Some(g.field_rect().center());
    w.resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Middle);
    w.resource_mut::<AccumulatedMouseMotion>().delta = vec2(95., 0.);
    g.camera(&controls.get(&w).unwrap(), 1. / 60.);
    assert!(g.yaw.abs() > 0.2);
    assert!((g.span() - span).abs() < 0.001);
    assert!(g.project(center).distance(g.field_rect().center()) < 1.);
    let p = [-2150., -38.];
    assert!(Vec2::from(g.ground(g.project(p))).distance(p.into()) < 1.);
}
