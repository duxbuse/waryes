use super::*;
use crate::settings::{BARS, FOG, INTERFACE, QUALITY, REDUCED_FLASHES, RESET, SCORE};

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
    assert!(shows(&g, "05   /   No Sun Tomorrow"));
    let old = serde_json::to_value(g.settings).unwrap();
    g.perform(Action::Adjust(SCORE, -10));
    let saved = serde_json::to_value(g.settings).unwrap();
    assert_eq!(saved["music"], 60);
    assert_eq!(saved["effects"], 70);
    assert_ne!(old["score"], saved["score"]);
}

impl Layout {
    pub(super) fn preferences(&mut self, g: &Game) {
        let x = (g.size.x - 836.) * 0.5;
        let y = (g.size.y - 582.) * 0.5;
        let s = g.settings;
        self.block([x, y, 836., 582.], INK);
        self.block([x, y, 836., 2.], GOLD);
        for dx in [28., 438.] {
            for dy in [89., 302.] {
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
        self.label([x + 28., y + 290., 370., 26.], "GAMEPLAY", 14., GOLD);
        self.label([x + 438., y + 77., 370., 26.], "AUDIO", 14., GOLD);
        self.label([x + 438., y + 290., 370., 26.], "CAMERA", 14., GOLD);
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
            (5, 108., "Master volume", s.master),
            (SCORE, 152., "Music", s.score),
            (6, 196., "Ambience", s.ambience),
            (7, 240., "Sound effects", s.effects),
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
        self.label(
            [x + 438., y + 420., 370., 37.],
            "WASD pans even with units selected.",
            16.,
            IVORY,
        );
        self.label(
            [x + 438., y + 458., 370., 37.],
            "T attack move  •  Q stop  •  Y dig in  •  I fire ground",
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
            format!("F3    /    {fps}    /    {}", g.settings.quality.name()),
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
fn interface_size_is_configurable_in_graphics() {
    let mut g = Game::default();
    g.perform(Action::Settings);
    assert!(layout(&g).iter().any(|i| i.content == "Interface size"));
}
