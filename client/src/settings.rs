use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command as Process, Stdio},
    sync::mpsc,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_restores_defaults_including_legacy_preferences() {
        let mut s: Settings =
            serde_json::from_str(r#"{"grid":true,"effects":20,"scroll":80}"#).unwrap();
        assert_eq!(s.quality, Quality::High);
        assert_eq!(s.health_bars, HealthBars::Always);
        assert!(s.fog);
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
    fn frame_counter_averages_elapsed_time_and_discards_previous_window() {
        let mut counter = FrameRate::default();
        assert_eq!(counter.sample(0.), None);
        assert_eq!(counter.sample(0.125), None);
        assert_eq!(counter.sample(0.375), Some(4.));
        assert_eq!(counter.sample(0.5), Some(2.));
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

pub(super) const QUALITY: usize = 8;
pub(super) const BARS: usize = 9;
pub(super) const RESET: usize = 10;
pub(super) const FOG: usize = 11;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub quality: Quality,
    pub health_bars: HealthBars,
    pub shadows: bool,
    pub vsync: bool,
    pub grid: bool,
    pub fog: bool,
    pub edge: i32,
    pub scroll: i32,
    pub master: i32,
    pub music: i32,
    pub effects: i32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: Quality::High,
            health_bars: HealthBars::Always,
            shadows: true,
            vsync: true,
            grid: false,
            fog: true,
            edge: 35,
            scroll: 50,
            master: 40,
            music: 25,
            effects: 70,
        }
    }
}
impl Settings {
    fn path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("stellar-siege/settings.json"))
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        if let Some(path) = Self::path()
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
            6 => self.music = (self.music + d).clamp(0, 100),
            7 => self.effects = (self.effects + d).clamp(0, 100),
            QUALITY => {
                self.quality =
                    Quality::ALL[(self.quality as i32 + d.signum()).rem_euclid(4) as usize]
            }
            BARS => {
                self.health_bars =
                    HealthBars::ALL[(self.health_bars as i32 + d.signum()).rem_euclid(3) as usize]
            }
            FOG => self.fog = !self.fog,
            RESET => *self = Self::default(),
            _ => (),
        }
    }
}

/// Average actual elapsed time over half a second. This stays independent
/// of the fixed-rate simulation, fast-forward and the local pause state.
#[derive(Default)]
pub(super) struct FrameRate {
    seconds: f64,
    frames: u32,
}
impl FrameRate {
    fn sample(&mut self, delta: f64) -> Option<f64> {
        if delta <= 0. {
            return None;
        }
        self.seconds += delta;
        self.frames += 1;
        if self.seconds < 0.5 {
            return None;
        }
        let rate = f64::from(self.frames) / self.seconds;
        *self = Self::default();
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
        |fps| format!("{fps:.0} FPS   /   {:.2} ms", 1000. / fps),
    );
    *line = format!("{pace}\n{gpu}");
}

// Optional PulseAudio / PipeWire sink. Never block the simulation on an
// audio device. Synthesis is independent of simulation time and RNG.
#[derive(Default)]
pub(super) struct Mixer {
    sender: Option<mpsc::SyncSender<(Settings, bool)>>,
    last: u32,
}
fn mix(rx: mpsc::Receiver<(Settings, bool)>) {
    let Ok(mut child) = Process::new("pacat")
        .args([
            "--playback",
            "--raw",
            "--rate=22050",
            "--channels=1",
            "--format=s16le",
            "--latency-msec=60",
            "--client-name=Stellar Siege",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let mut s = Settings::default();
    let mut n = 0u64;
    let mut hit = 0f32;
    let mut seed = 337u32;
    if let Some(mut output) = child.stdin.take() {
        'mix: loop {
            loop {
                match rx.try_recv() {
                    Ok((settings, shot)) => {
                        s = settings;
                        if shot {
                            hit = 1.;
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => break 'mix,
                }
            }
            let mut block = [0u8; 882];
            for frame in block.as_chunks_mut::<2>().0 {
                let t = n as f64 / 22050.;
                let tone = |hz: f64| (t * std::f64::consts::TAU * hz).sin() as f32;
                let drone =
                    (tone(55.) + 0.8 * tone(82.5) + 0.5 * tone(110.1)) * (0.6 + 0.3 * tone(0.12));
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let pulse = hit * (tone(98.) + hit * (seed as i32 as f32 / i32::MAX as f32));
                let v =
                    (drone * s.music as f32 * 0.48 + pulse * s.effects as f32) * s.master as f32;
                frame.copy_from_slice(&(v as i16).to_le_bytes());
                hit *= 0.9988;
                n += 1;
            }
            if output.write_all(&block).is_err() {
                break;
            }
        }
    }
    let _ = child.wait();
}
pub(super) fn sound(g: Res<Game>, mut mixer: Local<Mixer>) {
    if cfg!(feature = "playtest") || std::env::var_os("STELLAR_SILENT").is_some() {
        return;
    }
    if mixer.sender.is_none() {
        let (tx, rx) = mpsc::sync_channel(4);
        std::thread::spawn(move || mix(rx));
        mixer.sender = Some(tx);
    }
    let s = g.state();
    let hit = s.tick > mixer.last
        && s.units
            .iter()
            .any(|u| u.shot.is_some_and(|(tick, _)| tick > mixer.last));
    mixer.last = s.tick;
    if let Some(sender) = &mixer.sender {
        let _ = sender.try_send((g.settings, hit));
    }
}
