use super::*;
use Hotkey as H;
use KeyCode::*;
use hotkeys::{Edit as KeyEdit, Section};

fn click(g: &mut Game, action: Action) {
    let item = hud::layout(g)
        .into_iter()
        .find(|i| i.action == Some(action))
        .expect("missing button");
    g.cursor = Some(item.rect.center());
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Left);
    mouse.release(MouseButton::Left);
    let hit = g.pointer(&mouse, false).expect("button did not respond");
    assert!(hit == action);
    g.perform(hit);
}

fn press(g: &mut Game, keys: &[KeyCode]) {
    let mut input = ButtonInput::default();
    for &k in keys {
        input.press(k);
    }
    if let Some(action) = g.keyboard_action(&input) {
        g.perform(action);
    }
}

fn bind(g: &mut Game, h: Hotkey, keys: &[KeyCode]) {
    click(g, Action::Keys(KeyEdit::Page(h.section())));
    click(g, Action::Keys(KeyEdit::Listen(h)));
    press(g, keys);
}

#[test]
fn all_hotkeys_have_distinct_click_targets_and_compatible_defaults() {
    let mut g = Game {
        size: vec2(1280., 720.),
        ..default()
    };
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    let mut seen = Vec::new();
    for &(section, _) in hotkeys::SECTIONS {
        click(&mut g, Action::Keys(KeyEdit::Page(section)));
        let mut buttons = Vec::new();
        for item in hud::layout(&g) {
            let Some(action) = item.action else { continue };
            assert!(item.rect.min.cmpge(Vec2::ZERO).all() && item.rect.max.cmple(g.size).all());
            assert!(buttons.iter().all(|&b| item.rect.intersect(b).area() == 0.));
            buttons.push(item.rect);
            assert!(hud::hit(&g, item.rect.center()) == Some(action));
            if let Action::Keys(KeyEdit::Listen(h)) = action {
                assert_eq!(h.section(), section);
                assert_eq!(item.caption(), h.default_key().label());
                assert!(
                    g.settings
                        .keys
                        .conflicts(h, h.default_key())
                        .next()
                        .is_none(),
                    "{h:?}"
                );
                assert!(!seen.contains(&h));
                seen.push(h);
            }
        }
    }
    assert_eq!(seen.len(), H::ALL.len());
}

#[test]
fn saved_hotkeys_change_controls_and_guide_but_leave_hud_labels_plain() {
    let mut g = Game::default();
    g.settings.master = 17;
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    bind(&mut g, H::Fast, &[ControlLeft, KeyU]);
    bind(&mut g, H::Smoke, &[KeyG]);
    bind(&mut g, H::Fire, &[KeyH]);
    click(&mut g, Action::Settings);
    let mut g = Game::default();
    assert_eq!(g.settings.master, 17);
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let items = hud::layout(&g);
    assert!(
        items
            .iter()
            .any(|i| i.action == Some(Action::Mode(Mode::Fast)) && i.caption() == "Fast")
    );
    assert!(items.iter().any(|i| i.caption().starts_with("Smoke shell")));
    assert!(items.iter().all(|i| i.caption() != "Ctrl+U"));
    press(&mut g, &[KeyF]);
    press(&mut g, &[KeyB]);
    assert!(g.mode == Mode::Move);
    press(&mut g, &[ControlRight, KeyU]);
    assert!(g.mode == Mode::Fast);
    press(&mut g, &[KeyG]);
    assert!(g.mode == Mode::SmokeShell);
    press(&mut g, &[KeyH]);
    assert!(g.holding_fire());
    g.perform(Action::Guide(Some(3)));
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.caption().contains("H holds fire"))
    );
}

#[test]
fn cancelling_a_conflict_preserves_both_orders_and_replacing_only_unbinds_the_shared_scope() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    g.perform(Action::Menu);
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    bind(&mut g, H::Smoke, &[Space]);
    assert!(!g.paused && !g.settings.keys.changed(H::Smoke));
    assert!(
        hud::layout(&g)
            .iter()
            .any(|i| i.caption().contains("unbind Stop"))
    );
    press(&mut g, &[Escape]);
    assert!(!g.settings.keys.changed(H::Stop));
    bind(&mut g, H::Smoke, &[Space]);
    click(&mut g, Action::Keys(KeyEdit::Replace));
    assert_eq!(g.key_label(H::Smoke), "Space");
    assert!(g.settings.keys.get(H::Stop).is_none());
    assert_eq!(g.key_label(H::ReplayPause), "Space");
    click(&mut g, Action::Keys(KeyEdit::Listen(H::Smoke)));
    click(&mut g, Action::Keys(KeyEdit::DefaultKey));
    assert_eq!(g.key_label(H::Smoke), "B");
    click(&mut g, Action::Keys(KeyEdit::Listen(H::Fire)));
    click(&mut g, Action::Keys(KeyEdit::Clear));
    click(&mut g, Action::Settings);
    let saved = Settings::load();
    assert!(saved.keys.get(H::Fire).is_none() && saved.keys.get(H::Stop).is_none());
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    click(&mut g, Action::Keys(KeyEdit::Reset));
    assert!(H::ALL.iter().all(|&h| !g.settings.keys.changed(h)));
}

#[test]
fn capturing_menu_keys_is_modal_and_shift_chords_take_precedence_over_pan() {
    let mut g = Game::default();
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    bind(&mut g, H::Menu, &[F3]);
    assert!(g.diagnostics.is_none());
    press(&mut g, &[Escape]);
    bind(&mut g, H::Guide, &[Enter]);
    assert!(g.options && g.guide.is_none());
    press(&mut g, &[Escape]);
    bind(&mut g, H::Up, &[KeyK]);
    bind(&mut g, H::Stop, &[ShiftLeft, KeyK]);
    bind(&mut g, H::Sight, &[KeyU]);
    bind(&mut g, H::Queue, &[KeyN]);
    bind(&mut g, H::Save2, &[ControlLeft, KeyL]);
    bind(&mut g, H::Recall2, &[KeyG]);
    bind(&mut g, H::Card1, &[KeyH]);
    bind(&mut g, H::Rewind, &[KeyB]);
    click(&mut g, Action::Settings);
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let mut keys = ButtonInput::default();
    keys.press(KeyK);
    assert!(g.held(H::Up, &keys));
    keys.press(ShiftRight);
    assert!(!g.held(H::Up, &keys));
    assert!(g.keyboard(&keys) == Some(Action::Command(Command::Stop)));
    keys = ButtonInput::default();
    keys.press(KeyU);
    keys.press(KeyN);
    assert!(g.held(H::Queue, &keys) && g.held(H::Sight, &keys));
    let picked = g.selected.clone();
    press(&mut g, &[ControlRight, KeyL]);
    g.perform(Action::Clear);
    press(&mut g, &[KeyG]);
    assert_eq!(g.selected, picked);
    press(&mut g, &[KeyH]);
    assert!(g.buying.is_some());
    g.history.cursor = Some(0);
    keys = ButtonInput::default();
    keys.press(KeyB);
    assert!(g.keyboard(&keys) == Some(Action::Seek(-10)));
}

#[test]
fn modifier_alone_binds_on_release_and_escape_can_be_reassigned() {
    let mut g = Game::default();
    click(&mut g, Action::Settings);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    click(&mut g, Action::Keys(KeyEdit::Listen(H::Queue)));
    let mut input = ButtonInput::default();
    input.press(ControlRight);
    assert!(g.keyboard(&input).is_none());
    assert_eq!(g.key_label(H::Queue), "Shift");
    input.clear();
    input.release(ControlRight);
    assert!(g.keyboard(&input).is_none());
    assert_eq!(g.key_label(H::Queue), "Ctrl");
    bind(&mut g, H::Back, &[KeyK]);
    click(&mut g, Action::Keys(KeyEdit::Page(Section::Orders)));
    click(&mut g, Action::Keys(KeyEdit::Listen(H::Stop)));
    click(&mut g, Action::Keys(KeyEdit::UseEscape));
    click(&mut g, Action::Settings);
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let mut keys = ButtonInput::default();
    keys.press(Escape);
    assert!(g.keyboard(&keys) == Some(Action::Command(Command::Stop)));
    keys.press(ControlLeft);
    assert!(g.held(H::Queue, &keys));
}
