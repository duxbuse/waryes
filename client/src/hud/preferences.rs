use super::*;
use crate::settings::{BARS, FOG, QUALITY, RESET};

impl Layout {
    pub(super) fn preferences(&mut self, g: &Game) {
        let x = (g.size.x - 836.) * 0.5;
        let y = (g.size.y - 532.) * 0.5;
        let s = g.settings;
        self.block([x, y, 836., 532.], INK);
        self.label([x + 28., y + 13., 300., 52.], "Settings", 30., IVORY);
        self.label([x + 28., y + 77., 370., 26.], "GRAPHICS", 14., GOLD);
        self.label([x + 28., y + 290., 370., 26.], "GAMEPLAY", 14., GOLD);
        self.label([x + 438., y + 77., 370., 26.], "AUDIO", 14., GOLD);
        self.label([x + 438., y + 290., 370., 26.], "CAMERA", 14., GOLD);
        for (key, dy, title, value) in [
            (QUALITY, 108., "Quality", s.quality.name()),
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
            (0, 157., "Shadows", s.shadows),
            (1, 206., "VSync", s.vsync),
            (2, 371., "Map grid", s.grid),
            (FOG, 420., "Fog of war", s.fog),
        ] {
            self.label([x + 28., y + dy, 157., 37.], title, 16., IVORY);
            self.small(
                [x + 187., y + dy, 212., 37.],
                if enabled { "ON" } else { "OFF" },
                Action::Adjust(key, 1),
                enabled,
            );
        }
        for (key, dy, title, value) in [
            (5, 108., "Master volume", s.master),
            (6, 157., "Music", s.music),
            (7, 206., "Sound effects", s.effects),
            (3, 322., "Edge pan", s.edge),
            (4, 371., "Zoom speed", s.scroll),
        ] {
            self.label([x + 438., y + dy, 152., 37.], title, 16., IVORY);
            self.small(
                [x + 596., y + dy, 39., 37.],
                "−",
                Action::Adjust(key, -10),
                false,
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
            self.small(
                [x + 769., y + dy, 39., 37.],
                "+",
                Action::Adjust(key, 10),
                false,
            );
        }
        let shadows = if s.shadows {
            format!("{} px shadows", s.quality.shadows())
        } else {
            "Shadows off".to_string()
        };
        self.label(
            [x + 28., y + 245., 375., 30.],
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
            [x + 438., y + 423., 370., 30.],
            "Fog shading never changes enemy spotting.",
            14.,
            MUTED,
        );
        self.button(
            [x + 28., y + 467., 250., 43.],
            "Restore defaults",
            Action::Adjust(RESET, 1),
            false,
        );
        self.button(
            [x + 535., y + 467., 273., 43.],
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
        let x = g.size.x * 0.5 - 250.;
        let y = if g.field_open() && !g.options {
            72.
        } else {
            8.
        };
        self.block([x, y, 500., 54.], INK);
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
