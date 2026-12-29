use super::*;
use crate::settings::{BARS, FOG, INTERFACE, QUALITY, REDUCED_FLASHES, RESET, SCORE, VOICES};
use hotkeys::Edit;

pub(super) fn diagnostics_area(g: &Game) -> Rect {
    let mut x = g.size.x * 0.5 - 250.;
    if g.roster_open && !g.docked() && g.field_open() {
        x = x.max(board::roster_area(g).max.x + 8.);
    }
    let y = if g.field_open() && !g.options {
        72.
    } else {
        8.
    };
    Rect::new(x, y, x + 500., y + 54.)
}

#[test]
fn unit_voices_are_adjustable_from_both_menus() {
    use crate::settings::InterfaceSize;

    let mut g = Game::default();
    for room in [Room::Home, Room::Practice] {
        if room == Room::Practice {
            g.launch(room);
            g.perform(Action::Starter);
            g.perform(Action::Vote);
            g.perform(Action::Menu);
        }
        g.perform(Action::Settings);
        for (size, interface) in [
            (vec2(800., 480.), InterfaceSize::Large),
            (vec2(1265., 1545.), InterfaceSize::Adaptive),
            (vec2(1920., 1080.), InterfaceSize::Compact),
        ] {
            g.settings.interface = interface;
            g.size = size / interface.scale(size);
            for (delta, value) in [(-10, "80%"), (10, "70%")] {
                let items = layout(&g);
                let row = items
                    .iter()
                    .find(|i| i.content == "Unit voices")
                    .unwrap()
                    .rect;
                assert!(
                    items
                        .iter()
                        .any(|i| i.rect.min.y == row.min.y && i.content == value)
                );
                let change = Action::Adjust(VOICES, delta);
                let button = items
                    .iter()
                    .find(|i| i.action == Some(change))
                    .unwrap()
                    .rect;
                assert_eq!(button.min.y, row.min.y);
                assert!(button.max.cmple(g.size).all() && row.min.cmpge(Vec2::ZERO).all());
                assert!(
                    items
                        .iter()
                        .filter(|i| !i.content.is_empty() && i.action != Some(change))
                        .all(|i| i.rect.intersect(button).is_empty())
                );
                assert!(hit(&g, button.center()) == Some(change));
                g.perform(change);
            }
        }
        g.perform(Action::Settings);
    }
}

#[test]
fn the_score_has_its_own_slider_and_keeps_old_ambience_values() {
    let mut g = Game {
        settings: serde_json::from_str(r#"{"music":60,"effects":70}"#).unwrap(),
        ..Default::default()
    };
    g.perform(Action::Settings);
    let shows = |g: &Game, name: &str| layout(g).iter().any(|i| i.content == name);
    assert!(shows(&g, "Ambience") && shows(&g, "60%"));
    assert!(shows(&g, "Music"));
    assert!(shows(&g, "01   /   Cold Abbey"));
    g.perform(Action::Track(-1));
    assert!(shows(&g, "10   /   Names in Stone"));
    g.perform(Action::Track(1));
    assert!(shows(&g, "01   /   Cold Abbey"));
    let old = serde_json::to_value(g.settings).unwrap();
    g.perform(Action::Adjust(SCORE, -10));
    let saved = serde_json::to_value(g.settings).unwrap();
    assert_eq!(saved["music"], 60);
    assert_eq!(saved["effects"], 70);
    assert_ne!(old["score"], saved["score"]);
}

impl Layout {
    pub(super) fn preferences(&mut self, g: &Game) {
        if let Some(editor) = &g.key_editor {
            self.hotkey_editor(g, editor);
            return;
        }
        let x = (g.size.x - 836.) * 0.5;
        let y = (g.size.y - 582.) * 0.5;
        let s = &g.settings;
        self.block([x, y, 836., 582.], INK);
        self.block([x, y, 836., 2.], GOLD);
        for dx in [28., 438.] {
            for dy in [89., 308.] {
                self.block([x + dx + 102., y + dy, 268., 1.], RULE);
            }
        }
        self.label([x + 28., y + 13., 300., 52.], "Settings", 30., IVORY);
        self.small([x + 438., y + 21., 39., 37.], "‹", Action::Track(-1), false);
        self.text(
            [x + 482., y + 21., 282., 37.],
            g.playlist.label(),
            16.,
            IVORY,
            NAVY,
        );
        self.small([x + 769., y + 21., 39., 37.], "›", Action::Track(1), false);
        self.label([x + 28., y + 77., 370., 26.], "GRAPHICS", 14., GOLD);
        self.label([x + 28., y + 296., 370., 26.], "GAMEPLAY", 14., GOLD);
        self.label([x + 438., y + 77., 370., 26.], "AUDIO", 14., GOLD);
        self.label([x + 438., y + 296., 370., 26.], "CAMERA", 14., GOLD);
        for (key, dy, title, value) in [
            (QUALITY, 104., "Quality", s.quality.name()),
            (INTERFACE, 142., "Interface size", s.interface.name()),
            (BARS, 322., "Health bars", s.health_bars.name()),
        ] {
            self.label([x + 28., y + dy, 157., 37.], title, 16., IVORY);
            self.small(
                [x + 187., y + dy, 39., 37.],
                "‹",
                Action::Adjust(key, -1),
                false,
            );
            self.text([x + 231., y + dy, 124., 37.], value, 14., IVORY, NAVY);
            self.small(
                [x + 360., y + dy, 39., 37.],
                "›",
                Action::Adjust(key, 1),
                false,
            );
        }
        for (key, dy, title, enabled) in [
            (0, 180., "Shadows", s.shadows),
            (1, 218., "VSync", s.vsync),
            (2, 371., "Map grid", s.grid),
            (FOG, 420., "Fog of war", s.fog),
            (REDUCED_FLASHES, 469., "Reduce flashes", s.reduced_flashes),
        ] {
            self.label([x + 28., y + dy, 157., 37.], title, 16., IVORY);
            let top = y + dy + 3.;
            self.text(
                [x + 187., top, 212., 31.],
                if enabled { "ON" } else { "OFF" },
                13.,
                if enabled { GREEN } else { MUTED },
                NAVY,
            )
            .action = Some(Action::Adjust(key, 1));
            self.block([x + 187., top, 3., 31.], if enabled { GREEN } else { RULE });
        }
        for (key, dy, title, value) in [
            (5, 104., "Master volume", s.master),
            (SCORE, 142., "Music", s.score),
            (6, 180., "Ambience", s.ambience),
            (7, 218., "Sound effects", s.effects),
            (VOICES, 256., "Unit voices", s.voices),
            (3, 322., "Edge pan", s.edge),
            (4, 371., "Zoom speed", s.scroll),
        ] {
            self.label([x + 438., y + dy, 152., 37.], title, 16., IVORY);
            self.small_if(
                [x + 596., y + dy, 39., 37.],
                "−",
                Action::Adjust(key, -10),
                value > if key == 4 { 10 } else { 0 },
            );
            self.text(
                [x + 640., y + dy, 124., 37.],
                format!("{value}%"),
                15.,
                IVORY,
                NAVY,
            );
            self.block(
                [x + 640., y + dy + 34., 124. * value as f32 / 100., 3.],
                TEAM[0],
            );
            self.small_if(
                [x + 769., y + dy, 39., 37.],
                "+",
                Action::Adjust(key, 10),
                value < 100,
            );
        }
        let shadows = if s.shadows {
            format!("{} px shadows", s.quality.shadows())
        } else {
            "Shadows off".to_string()
        };
        self.label(
            [x + 28., y + 255., 375., 30.],
            format!(
                "{}   /   {shadows}   /   {}",
                if s.quality.msaa() == Msaa::Off {
                    "MSAA off"
                } else {
                    "4× MSAA"
                },
                if s.quality.bloom().is_some() {
                    "Bloom on"
                } else {
                    "Bloom off"
                }
            ),
            13.,
            MUTED,
        );
        self.button(
            [x + 438., y + 423., 370., 40.],
            "Hotkeys",
            Action::Keys(Edit::Page(default())),
            false,
        );
        self.label(
            [x + 438., y + 467., 370., 30.],
            "Edit commands, camera and keyboard shortcuts",
            14.,
            MUTED,
        );
        self.button(
            [x + 28., y + 517., 250., 43.],
            "Restore defaults",
            Action::Adjust(RESET, 1),
            false,
        );
        self.button(
            [x + 535., y + 517., 273., 43.],
            "Save & return",
            Action::Settings,
            true,
        );
    }
    pub(super) fn diagnostics(&mut self, g: &Game) {
        let Some(line) = &g.diagnostics else {
            return;
        };
        let (fps, gpu) = line.split_once('\n').unwrap_or((line.as_str(), ""));
        let area = diagnostics_area(g);
        let [x, y] = area.min.to_array();
        self.block([x, y, area.width(), area.height()], INK);
        self.text(
            [x + 6., y + 3., 488., 24.],
            format!("{fps}    /    {}", g.settings.quality.name()),
            14.,
            GREEN,
            CLEAR,
        );
        self.text(
            [x + 6., y + 27., 488., 22.],
            short(gpu, 56),
            13.,
            IVORY,
            CLEAR,
        );
    }
}

#[cfg(test)]
#[test]
fn ambience_control_keeps_the_saved_background_volume() {
    let mut g = Game::default();
    g.settings.ambience = 40;
    let mut layout = Layout::default();
    layout.preferences(&g);
    let label = layout
        .0
        .iter()
        .find(|i| i.content == "Ambience")
        .expect("ambience label");
    assert!(
        layout
            .0
            .iter()
            .any(|i| i.rect.min.y == label.rect.min.y && i.content == "40%")
    );
    g.perform(Action::Adjust(6, 10));
    assert_eq!(g.settings.ambience, 50);
}

#[test]
fn settings_offers_a_hotkey_editor() {
    let mut g = Game::default();
    g.perform(Action::Settings);
    let items = layout(&g);
    let button = items
        .iter()
        .find(|i| i.content == "Hotkeys")
        .expect("Hotkeys button");
    assert!(button.action.is_some());
    assert!(hit(&g, button.rect.center()) == button.action);
}

impl Layout {
    fn hotkey_editor(&mut self, g: &Game, editor: &hotkeys::Editor) {
        let [x, y] = ((g.size - vec2(1060., 644.)) * 0.5).to_array();
        let bindings = &g.settings.keys;
        self.block([x, y, 1060., 644.], INK);
        self.block([x, y, 1060., 2.], GOLD);
        self.label([x + 26., y + 10., 310., 44.], "Hotkeys", 28., IVORY);
        self.label(
            [x + 466., y + 16., 564., 34.],
            "Select a key to change it. Gold marks custom bindings.",
            15.,
            MUTED,
        );
        for (i, &(section, name)) in hotkeys::SECTIONS.iter().enumerate() {
            let left = x + 26. + i as f32 * 169.;
            let selected = editor.page == section;
            self.text(
                [left, y + 64., 163., 36.],
                name,
                15.,
                if selected { GOLD } else { IVORY },
                if selected { SELECTED } else { NAVY },
            )
            .action = Some(Action::Keys(Edit::Page(section)));
            if selected {
                self.block([left, y + 98., 163., 2.], GOLD);
            }
        }
        let entries = Hotkey::ALL
            .iter()
            .copied()
            .filter(|h| h.section() == editor.page);
        let rows = entries.clone().count().div_ceil(2);
        for col in 0..2 {
            let left = x + 26. + col as f32 * 516.;
            for (offset, label) in [(10., "ACTION"), (300., "KEY")] {
                self.label([left + offset, y + 108., 150., 27.], label, 12., MUTED);
            }
        }
        for (i, h) in entries.enumerate() {
            let left = x + 26. + (i / rows) as f32 * 516.;
            let top = y + 138. + (i % rows) as f32 * 39.;
            let active = editor.listening == Some(h);
            let changed = bindings.changed(h);
            let ink = if changed { GOLD } else { IVORY };
            self.block([left, top, 492., 36.], if active { SELECTED } else { NAVY });
            self.label([left + 10., top, 275., 36.], h.title(), 15., IVORY);
            let key = if active {
                editor
                    .conflict
                    .map_or_else(|| "Press a key…".into(), hotkeys::Chord::label)
            } else {
                bindings.label(h)
            };
            let font = (271. / key.len().max(1) as f32).min(15.);
            self.text(
                [left + 292., top + 2., 198., 32.],
                key,
                font,
                if active { INK } else { ink },
                if active { GOLD } else { RAISED },
            )
            .action = Some(Action::Keys(Edit::Listen(h)));
        }
        self.block([x + 26., y + 534., 1008., 1.], RULE);
        if let Some(h) = editor.listening {
            if let Some(chord) = editor.conflict {
                let others = bindings
                    .conflicts(h, chord)
                    .map(Hotkey::title)
                    .collect::<Vec<_>>()
                    .join(", ");
                self.label(
                    [x + 26., y + 540., 1008., 32.],
                    format!(
                        "{} is already assigned. Replacing it will unbind {}.",
                        chord.label(),
                        others
                    ),
                    15.,
                    GOLD,
                );
                self.button(
                    [x + 616., y + 580., 194., 42.],
                    "Cancel",
                    Action::Keys(Edit::Cancel),
                    false,
                );
                self.button(
                    [x + 820., y + 580., 214., 42.],
                    "Replace binding",
                    Action::Keys(Edit::Replace),
                    true,
                );
            } else {
                self.label(
                    [x + 26., y + 540., 1008., 32.],
                    format!(
                        "{}   /   Press a key or combination with Ctrl, Shift or Alt. Esc cancels.",
                        h.title()
                    ),
                    15.,
                    GOLD,
                );
                self.button(
                    [x + 26., y + 580., 215., 42.],
                    "Unbind",
                    Action::Keys(Edit::Clear),
                    false,
                );
                self.button(
                    [x + 251., y + 580., 270., 42.],
                    &format!("Default   /   {}", h.default_key().label()),
                    Action::Keys(Edit::DefaultKey),
                    false,
                );
                self.button(
                    [x + 531., y + 580., 240., 42.],
                    "Use Esc",
                    Action::Keys(Edit::UseEscape),
                    false,
                );
                self.button(
                    [x + 781., y + 580., 253., 42.],
                    "Cancel",
                    Action::Keys(Edit::Cancel),
                    false,
                );
            }
        } else {
            let hint = match editor.page {
                hotkeys::Section::Camera => {
                    "Hold a pan or view key to use it. Replay and battle can share shortcuts."
                }
                hotkeys::Section::Groups => {
                    "Save a selection, recall it with one press or double-tap to centre the camera."
                }
                hotkeys::Section::Cards => {
                    "Cards count from the first available card on the current page. Alternate shortcuts are under Deck."
                }
                hotkeys::Section::Deck => {
                    "Categories skip empty entries. Card shortcuts here work alongside the keys under Cards."
                }
                _ => "Choose a binding to set a new shortcut, clear it or restore its default.",
            };
            self.label([x + 26., y + 540., 1008., 32.], hint, 15., MUTED);
            self.button(
                [x + 26., y + 580., 244., 42.],
                "Restore all hotkeys",
                Action::Keys(Edit::Reset),
                false,
            );
            self.button(
                [x + 580., y + 580., 194., 42.],
                "Back to settings",
                Action::Keys(Edit::Back),
                false,
            );
            self.button(
                [x + 784., y + 580., 250., 42.],
                "Save & return",
                Action::Settings,
                true,
            );
        }
    }
}
