use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_saves_settings_and_armoury_under_roaming_appdata() {
        let root = std::env::temp_dir().join("Roaming");
        let lookup = |name: &str| (name == "APPDATA").then(|| root.clone());
        for (file, name) in [
            (UserFile::Settings, "settings.json"),
            (UserFile::Armoury, "armoury.json"),
        ] {
            assert_eq!(
                file.path_with(true, lookup),
                Some(root.join("stellar-siege").join(name))
            );
        }
    }

    #[test]
    fn linux_respects_absolute_xdg_directories_and_home_fallbacks() {
        let root = std::env::temp_dir();
        let lookup = |name: &str| match name {
            "HOME" => Some(root.join("home")),
            "XDG_CONFIG_HOME" => Some(root.join("config")),
            "XDG_DATA_HOME" => Some(PathBuf::from("relative")),
            _ => None,
        };
        assert_eq!(
            UserFile::Settings.path_with(false, lookup),
            Some(root.join("config/stellar-siege/settings.json"))
        );
        assert_eq!(
            UserFile::Armoury.path_with(false, lookup),
            Some(root.join("home/.local/share/stellar-siege/armoury.json"))
        );
    }

    #[test]
    fn legacy_wasd_choice_is_ignored_without_losing_other_preferences() {
        for old in [false, true] {
            let loaded: Settings = serde_json::from_value(serde_json::json!({
                "fixed_wasd": old, "scroll": 70, "master": 15, "grid": true
            }))
            .unwrap();
            let saved = serde_json::to_value(loaded).unwrap();
            assert!(saved.get("fixed_wasd").is_none());
            assert_eq!((loaded.scroll, loaded.master, loaded.grid), (70, 15, true));
        }
    }

    #[test]
    fn legacy_audio_settings_gain_an_independent_unit_voice_volume() {
        let mut s: Settings =
            serde_json::from_str(r#"{"music":60,"score":30,"effects":0}"#).unwrap();
        assert_eq!(s.voices, 80);
        s.adjust(VOICES, -90);
        s.save();
        let saved = Settings::load();
        assert_eq!(saved.voices, 0);
        assert_eq!((saved.ambience, saved.score, saved.effects), (60, 30, 0));
        s.adjust(VOICES, 110);
        assert_eq!(s.voices, 100);
        s.adjust(RESET, 1);
        assert_eq!(s.voices, 80);
    }

    #[test]
    fn reset_restores_defaults_including_legacy_preferences() {
        let mut s: Settings =
            serde_json::from_str(r#"{"grid":true,"effects":20,"scroll":80}"#).unwrap();
        assert_eq!(s.quality, Quality::High);
        assert_eq!(s.health_bars, HealthBars::Always);
        assert!(s.fog);
        assert!(!s.reduced_flashes);
        s.adjust(REDUCED_FLASHES, 1);
        let saved: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(saved.reduced_flashes);
        s.adjust(FOG, 1);
        assert!(!s.fog);
        s.adjust(QUALITY, 1);
        s.adjust(BARS, -1);
        s.adjust(RESET, 1);
        assert_eq!(
            serde_json::to_value(s).unwrap(),
            serde_json::to_value(Settings::default()).unwrap()
        );
    }

    #[test]
    fn graphics_and_health_choices_round_trip_and_wrap() {
        let mut s = Settings::default();
        let mut profiles = std::collections::HashSet::new();
        for _ in 0..4 {
            let q = s.quality;
            assert!(matches!(q.msaa(), Msaa::Off | Msaa::Sample4));
            assert!(q.shadows().is_power_of_two());
            profiles.insert((q.msaa(), q.shadows(), q.bloom()));
            s.adjust(QUALITY, 1);
        }
        assert_eq!(profiles.len(), 4);
        assert_eq!(s.quality, Quality::High);
        for expected in [[true, true], [false, true], [false, false]] {
            assert_eq!([s.show_health(false), s.show_health(true)], expected);
            s.adjust(BARS, 1);
        }
        assert_eq!(s.health_bars, HealthBars::Always);
        s.adjust(QUALITY, -1);
        s.adjust(BARS, -1);
        let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(restored.quality, Quality::Medium);
        assert_eq!(restored.health_bars, HealthBars::Never);
    }

    #[test]
    fn interface_size_round_trips_and_preserves_layout_minima() {
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        let hd = vec2(1920., 1080.);
        assert_eq!(s.interface.scale(hd), 1.2);
        for expected in [
            InterfaceSize::Large,
            InterfaceSize::Compact,
            InterfaceSize::Adaptive,
        ] {
            s.adjust(INTERFACE, 1);
            let restored: Settings =
                serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
            assert_eq!(restored.interface, expected);
            for size in [
                vec2(800., 480.),
                vec2(1280., 720.),
                vec2(1265., 1545.),
                hd,
                hd * 2.,
            ] {
                let logical = size / s.interface.scale(size);
                assert!(logical.x >= 1279.99 && logical.y >= 719.99);
            }
        }
        s.adjust(INTERFACE, -1);
        assert!(s.interface.scale(hd) < InterfaceSize::Adaptive.scale(hd));
        assert_eq!(InterfaceSize::Large.scale(hd), 1.5);
    }

    #[test]
    fn frame_counter_averages_elapsed_time_and_discards_previous_window() {
        let mut counter = FrameRate::default();
        assert_eq!(counter.sample(0.), None);
        assert!(counter.sample(0.125).is_none());
        assert_eq!(counter.sample(0.375).unwrap().fps, 4.);
        assert_eq!(counter.sample(0.5).unwrap().fps, 2.);
    }

    #[test]
    fn frame_percentiles_preserve_long_frames_and_use_real_time() {
        let mut intervals = vec![0.010; 100];
        intervals[0] = 0.270;
        intervals[1..6].fill(0.040);
        let stats = FrameSummary::measure(&mut intervals);
        assert_eq!(stats.p50_ms, 10.);
        assert_eq!(stats.p95_ms, 40.);
        assert_eq!(stats.p99_ms, 40.);
        assert_eq!(stats.max_ms, 270.);
        assert_eq!(stats.over_33_ms, 6);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];
    pub fn name(self) -> &'static str {
        ["Low", "Medium", "High", "Ultra"][self as usize]
    }
    /// WebGPU baseline sample counts. Modes with 2× or 8× MSAA are optional
    /// on Linux drivers, so they must not be assumed for every render target.
    pub fn msaa(self) -> Msaa {
        match self {
            Self::Low | Self::Medium => Msaa::Off,
            Self::High | Self::Ultra => Msaa::Sample4,
        }
    }
    pub fn shadows(self) -> usize {
        512 << self as usize
    }
    pub fn bloom(self) -> Option<u32> {
        [None, Some(256), Some(512), Some(1024)][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum HealthBars {
    Always,
    Selected,
    Never,
}

impl HealthBars {
    const ALL: [Self; 3] = [Self::Always, Self::Selected, Self::Never];
    pub fn name(self) -> &'static str {
        ["Always", "Selected only", "Never"][self as usize]
    }
}

pub(super) const SCORE: usize = 14;
pub(super) const QUALITY: usize = 8;
pub(super) const BARS: usize = 9;
pub(super) const RESET: usize = 10;
pub(super) const FOG: usize = 11;
pub(super) const REDUCED_FLASHES: usize = 13;
pub(super) const INTERFACE: usize = 15;
pub(super) const VOICES: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum InterfaceSize {
    Compact,
    #[default]
    Adaptive,
    Large,
}

impl InterfaceSize {
    pub fn name(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Adaptive => "Adaptive",
            Self::Large => "Large",
        }
    }

    pub fn scale(self, window: Vec2) -> f32 {
        // Keep the 1280 × 720 layout usable on small windows. Larger screens
        // get more terrain instead of scaling every panel to fill the edge.
        let fit = (window.x / 1280.).min(window.y / 720.);
        match self {
            Self::Compact => (fit * 0.7).max(0.9).min(fit),
            Self::Adaptive => (fit * 0.8).max(1.).min(fit),
            Self::Large => fit,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub keys: hotkeys::Bindings,
    pub quality: Quality,
    pub interface: InterfaceSize,
    pub health_bars: HealthBars,
    pub shadows: bool,
    pub vsync: bool,
    pub grid: bool,
    pub fog: bool,
    pub reduced_flashes: bool,
    pub edge: i32,
    pub scroll: i32,
    pub master: i32,
    // Older builds stored the ambience slider under this name.
    #[serde(rename = "music")]
    pub ambience: i32,
    pub score: i32,
    pub effects: i32,
    pub voices: i32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: default(),
            quality: Quality::High,
            interface: InterfaceSize::default(),
            health_bars: HealthBars::Always,
            shadows: true,
            vsync: true,
            grid: false,
            fog: true,
            reduced_flashes: false,
            edge: 35,
            scroll: 50,
            master: 40,
            ambience: 25,
            score: 40,
            effects: 70,
            voices: 80,
        }
    }
}

pub(super) enum UserFile {
    Settings,
    Armoury,
}

impl UserFile {
    pub(super) fn path(self) -> Option<PathBuf> {
        #[cfg(not(test))]
        let lookup = |key: &str| std::env::var_os(key).map(PathBuf::from);
        // Closing the settings dialog saves immediately. Use a private profile
        // for each test thread, including when the test opens a second game.
        #[cfg(test)]
        let lookup = |_: &str| {
            thread_local! {
                static PROFILE: tempfile::TempDir = tempfile::tempdir().unwrap();
            }
            PROFILE.with(|dir| Some(dir.path().to_owned()))
        };
        self.path_with(cfg!(windows), lookup)
    }

    fn path_with(self, windows: bool, lookup: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
        let (name, xdg, fallback) = match self {
            Self::Settings => ("settings.json", "XDG_CONFIG_HOME", ".config"),
            Self::Armoury => ("armoury.json", "XDG_DATA_HOME", ".local/share"),
        };
        let dir = if windows {
            lookup("APPDATA").filter(|p| p.is_absolute())
        } else {
            lookup(xdg)
                .filter(|p| p.is_absolute())
                .or_else(|| lookup("HOME").map(|h| h.join(fallback)))
        }?;
        Some(dir.join("stellar-siege").join(name))
    }
}

impl Settings {
    pub fn load() -> Self {
        UserFile::Settings
            .path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let Some(path) = UserFile::Settings.path()
            && let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
            && let Ok(data) = serde_json::to_vec_pretty(self)
        {
            let temp = path.with_extension("new");
            if fs::write(&temp, data).is_ok() {
                let _ = fs::rename(temp, path);
            }
        }
    }
    pub fn show_health(&self, selected: bool) -> bool {
        match self.health_bars {
            HealthBars::Always => true,
            HealthBars::Selected => selected,
            HealthBars::Never => false,
        }
    }

    pub fn adjust(&mut self, index: usize, d: i32) {
        match index {
            0 => self.shadows = !self.shadows,
            1 => self.vsync = !self.vsync,
            2 => self.grid = !self.grid,
            3 => self.edge = (self.edge + d).clamp(0, 100),
            4 => self.scroll = (self.scroll + d).clamp(10, 100),
            5 => self.master = (self.master + d).clamp(0, 100),
            SCORE => self.score = (self.score + d).clamp(0, 100),
            6 => self.ambience = (self.ambience + d).clamp(0, 100),
            7 => self.effects = (self.effects + d).clamp(0, 100),
            VOICES => self.voices = (self.voices + d).clamp(0, 100),
            QUALITY => {
                self.quality =
                    Quality::ALL[(self.quality as i32 + d.signum()).rem_euclid(4) as usize]
            }
            BARS => {
                self.health_bars =
                    HealthBars::ALL[(self.health_bars as i32 + d.signum()).rem_euclid(3) as usize]
            }
            INTERFACE => {
                use InterfaceSize::*;
                self.interface = [Compact, Adaptive, Large]
                    [(self.interface as i32 + d.signum()).rem_euclid(3) as usize];
            }
            FOG => self.fog = !self.fog,
            REDUCED_FLASHES => self.reduced_flashes = !self.reduced_flashes,
            RESET => *self = Self::default(),
            _ => (),
        }
    }
}

/// Real frame intervals, including hitches beyond the virtual clock's cap.
#[derive(Debug, PartialEq, Serialize)]
pub(super) struct FrameSummary {
    pub frames: usize,
    pub fps: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub over_33_ms: usize,
}
impl FrameSummary {
    pub fn measure(samples: &mut [f64]) -> Self {
        let frames = samples.len();
        let seconds: f64 = samples.iter().sum();
        samples.sort_unstable_by(f64::total_cmp);
        let percentile = |p: usize| samples[(frames * p).div_ceil(100) - 1] * 1000.;
        Self {
            frames,
            fps: frames as f64 / seconds,
            p50_ms: percentile(50),
            p95_ms: percentile(95),
            p99_ms: percentile(99),
            max_ms: percentile(100),
            over_33_ms: samples.iter().filter(|&&dt| dt > 1. / 30.).count(),
        }
    }
}

#[derive(Default)]
pub(super) struct FrameRate {
    seconds: f64,
    samples: Vec<f64>,
}
impl FrameRate {
    fn sample(&mut self, delta: f64) -> Option<FrameSummary> {
        if !delta.is_finite() || delta <= 0. {
            return None;
        }
        self.seconds += delta;
        self.samples.push(delta);
        if self.seconds < 0.5 {
            return None;
        }
        let rate = FrameSummary::measure(&mut self.samples);
        self.seconds = 0.;
        self.samples.clear();
        Some(rate)
    }
}

pub(super) fn diagnose(
    mut g: ResMut<Game>,
    time: Res<Time<Real>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut rate: Local<FrameRate>,
) {
    let Some(line) = &mut g.diagnostics else {
        *rate = FrameRate::default();
        return;
    };
    let fps = rate.sample(time.delta_secs_f64());
    if !line.is_empty() && fps.is_none() {
        return;
    }
    let gpu = adapter.as_ref().map_or_else(
        || "GPU unavailable".to_string(),
        |a| format!("{}   /   {:?}", a.name, a.backend),
    );
    let pace = fps.map_or_else(
        || "Measuring frame rate…".to_string(),
        |m| {
            format!(
                "{:.0} FPS   /   {:.1} ms   /   p95 {:.1} ms",
                m.fps,
                1000. / m.fps,
                m.p95_ms
            )
        },
    );
    *line = format!("{pace}\n{gpu}");
}
