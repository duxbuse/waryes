//! Short original sounds, rendered once on the output thread. All variation
//! comes from clip-local seeds and has no connection to the battle RNG.
use std::f32::consts::TAU;

pub const RATE: usize = 48_000;
pub const TAKES: usize = 3;
pub const HORN_SECONDS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Rifle,
    Hull,
    Cannon,
    Energy,
    Lance,
    Launcher,
    Missile,
    Mortar,
    Artillery,
    Bomb,
    Flamer,
    Melee,
    Miss,
    Glance,
    Hit,
    Explosion,
    Intercept,
    Horn,
    Warning,
    Loss,
    Accept,
    Reject,
    Whistle,
    Ping,
}

use Sound::*;

pub const SOUNDS: [Sound; 24] = [
    Rifle, Hull, Cannon, Energy, Lance, Launcher, Missile, Mortar, Artillery, Bomb, Flamer, Melee,
    Miss, Glance, Hit, Explosion, Intercept, Horn, Warning, Loss, Accept, Reject, Whistle, Ping,
];

// Map the actual firing weapon. Several tanks and aircraft use more than
// one family, and some weapons are mounted on very different vehicles.
pub fn family(id: &str) -> Option<Sound> {
    if let Some(kind) = isle_rules::ShellKind::from_weapon(id) {
        return Some(match kind {
            isle_rules::ShellKind::Mortar | isle_rules::ShellKind::Plasma => Mortar,
            isle_rules::ShellKind::Rocket => Launcher,
            isle_rules::ShellKind::Missile => Missile,
            isle_rules::ShellKind::Ion => Lance,
            isle_rules::ShellKind::Howitzer => Artillery,
        });
    }
    Some(match id {
        "command_carbine"
        | "sdf_sniper_rifle"
        | "vanguard_sniper_rifle"
        | "vanguard_kinetic_carbine"
        | "vanguard_kinetic_pistol"
        | "vanguard_kinetic_rifle" => Rifle,
        "sdf_auto_cannon_30mm_air"
        | "sdf_heavy_auto_cannon_hull"
        | "sdf_heavy_auto_cannon_tripod"
        | "sdf_rotary_cannon_air"
        | "sdf_rotary_cannon_tank"
        | "sdf_skysweeper_cannon"
        | "vanguard_heavy_auto_cannon"
        | "vanguard_heavy_bolter_pintle"
        | "vanguard_hurricane_kinetic_array"
        | "vanguard_rotary_assault_cannon"
        | "vanguard_twin_heavy_auto_cannon"
        | "vanguard_twin_kinetic_rifle" => Hull,
        "sdf_cannon_120mm"
        | "sdf_behemoth_cannon"
        | "sdf_long_barrel_cannon"
        | "vanguard_hunter_kinetic_cannon" => Cannon,
        "sdf_centurion_pulse"
        | "sdf_heavy_laser_rifle"
        | "sdf_laser_rifle"
        | "sdf_laser_rifle_militia"
        | "sdf_laser_rifle_pintle"
        | "sdf_rapid_laser_cannon"
        | "vanguard_ion_rifle"
        | "vanguard_fusion_gun"
        | "vanguard_light_pulse_turret" => Energy,
        "sdf_heavy_laser_cannon_tripod"
        | "sdf_orbital_lance"
        | "sdf_tank_hunter_laser"
        | "vanguard_air_laser_cannon"
        | "vanguard_heavy_fusion_cannon"
        | "vanguard_heavy_laser_cannon"
        | "vanguard_hunter_laser_cannon"
        | "vanguard_ion_cannon"
        | "vanguard_turbo_laser"
        | "vanguard_twin_heavy_laser_cannon" => Lance,
        "vanguard_sticky" => Bomb,
        "sdf_flamer" => Flamer,
        "vanguard_saw_blade" | "vanguard_shock_hammer" | "vanguard_walker_fist" => Melee,
        _ => match isle_rules::Projectile::direct(id) {
            isle_rules::Projectile::Rocket => Launcher,
            isle_rules::Projectile::Missile => Missile,
            isle_rules::Projectile::Bomb => Bomb,
            _ => return None,
        },
    })
}

impl Sound {
    pub fn ui(self) -> bool {
        self.order() || self == Ping
    }

    pub fn order(self) -> bool {
        matches!(self, Accept | Reject)
    }

    pub fn alert(self) -> bool {
        matches!(self, Horn | Warning | Loss)
    }
    pub fn heavy(self) -> bool {
        matches!(
            self,
            Cannon | Artillery | Mortar | Launcher | Missile | Lance | Bomb | Explosion | Intercept
        )
    }
}

struct Clip {
    pcm: Vec<f32>,
    seed: u32,
    pitch: f32,
}

impl Clip {
    // Stagger the attacks like players taking the same breath. Each horn
    // lips up to pitch, opens into brighter harmonics and sags on release.
    fn war_horn(&mut self) {
        self.noise(0, 145., 85., 950., 0.38);
        self.noise(35, 450., 35., 95., 0.42);
        let ramp = |x: f32| {
            let x = x.clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        // A1, a slightly sharp unison and the fifth. Keeping a strong
        // second and third harmonic carries the call on smaller speakers.
        for (delay, hz, gain, flutter) in [
            (0, 55., 1., 4.3),
            (68, 55.62, 0.51, 3.7),
            (235, 82.31, 0.43, 4.8),
        ] {
            let mut phase = 0_f32;
            let mut breath = 0.;
            let start = delay * RATE / 1000;
            for (n, sample) in self.pcm[start..].iter_mut().take(RATE * 5 / 2).enumerate() {
                let t = n as f32 / RATE as f32;
                let rise = ramp(t / 0.18);
                let fall = ramp((t - 1.86) / 0.64);
                let swell = ramp((t - 0.8) / 0.86);
                let vibrato = (TAU * flutter * t).sin();
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                breath += 0.08 * (self.seed as i32 as f32 / i32::MAX as f32 - breath);
                let pitch = 1. - 0.103 * (1. - rise) - 0.078 * fall
                    + 0.005 * vibrato
                    + 0.009 * swell
                    + 0.032 * breath;
                phase = (phase + TAU * hz * pitch / RATE as f32) % TAU;
                let pressure = ramp(t / 0.095)
                    * (1. - fall)
                    * (0.82 + 0.18 * swell + 0.045 * vibrato + 0.17 * breath);
                let (fundamental, cosine) = phase.sin_cos();
                // sin((k + 1)x) = 2 cos(x) sin(kx) - sin((k - 1)x).
                let mut previous = 0.;
                let mut current = fundamental;
                let mut brass = 0.;
                for weight in [0.73, 0.56, 0.39, 0.29, 0.18, 0.14, 0.085, 0.063, 0.04, 0.03] {
                    (previous, current) = (current, 2. * cosine * current - previous);
                    brass += weight * current;
                }
                *sample += gain * pressure * (fundamental + pressure * brass);
            }
        }
        for sample in &mut self.pcm {
            *sample = (0.85 * *sample).tanh();
        }
        // Distant, progressively darker returns after the brass cuts off.
        for (delay, strength) in [(137, 0.21), (293, 0.14), (461, 0.09)] {
            let offset = delay * RATE / 1000;
            let mut reflection = 0.;
            for i in offset..self.pcm.len() {
                reflection += 0.09 * (self.pcm[i - offset] - reflection);
                self.pcm[i] += strength * reflection;
            }
        }
    }

    // Short fixed resonances for struck metal and UI signals.
    fn tone(&mut self, at: usize, decay: f32, hz: f32, gain: f32) {
        let mut phase: f32 = 0.;
        let mut level = gain;
        let fade = (-1000. / (RATE as f32 * decay)).exp();
        for sample in self.pcm[at * RATE / 1000..]
            .iter_mut()
            .take((decay * 320.) as usize)
        {
            *sample += level * phase.sin();
            phase += TAU * hz * self.pitch / RATE as f32;
            level *= fade;
        }
    }

    // A fast pressure rise, followed by a weaker negative lobe. The two
    // halves largely cancel at DC, without a pitched oscillator in the tail.
    fn pressure(&mut self, at: usize, width_ms: f32, gain: f32) {
        let width = RATE as f32 * width_ms / (1000. * self.pitch);
        let decay = (-1. / width).exp();
        let mut level = gain;
        for (i, sample) in self.pcm[at * RATE / 1000..]
            .iter_mut()
            .take((width * 10.) as usize)
            .enumerate()
        {
            *sample += level * (1. - i as f32 / width);
            level *= decay;
        }
    }

    fn blast(&mut self, upper: f32, roll: f32) {
        self.pressure(0, 295. / upper, 1.13);
        self.noise(0, 6., 740., 8700., 1.24);
        self.noise(1, 17., 230., 2520., 0.90);
        self.noise(2, roll * 0.44, 89., upper * 2.5, 1.05);
        self.noise(4, roll, 36., upper, 1.68);
        self.noise(27, roll * 0.86, 110., 914., 0.36);
    }

    // A broad resonant boost around the chest of the blast. Feed it
    // with the actual shot so each take has its own irregular low end.
    fn body(&mut self, hz: f32, strength: f32) {
        let k = TAU * hz * self.pitch / RATE as f32;
        let (mut low, mut band) = (0., 0.);
        for x in &mut self.pcm {
            low += k * band;
            band += k * (*x - low - band * 0.8);
            *x += band * strength;
        }
    }

    // Difference of two low-pass filters. The upper edge controls the
    // sharpness of the attack, the lower keeps rumble out of lighter shots.
    fn noise(&mut self, at: usize, decay: f32, low: f32, high: f32, gain: f32) {
        let coefficient = |hz: f32| 1. - (-TAU * hz * self.pitch / RATE as f32).exp();
        let (lo, hi) = (coefficient(low), coefficient(high));
        let (mut a, mut b, mut band) = (0., 0., 0.);
        let mut level = gain / hi.sqrt();
        let fade = (-1000. / (RATE as f32 * decay)).exp();
        for sample in self.pcm[at * RATE / 1000..]
            .iter_mut()
            .take((decay * 320.) as usize)
        {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = self.seed as i32 as f32 / i32::MAX as f32;
            a += lo * (white - a);
            b += hi * (white - b);
            // A second pole keeps broadband hiss out of the bass layers.
            band += hi * (b - a - band);
            *sample += level * band;
            level *= fade;
        }
    }
}

fn render(sound: Sound, take: usize) -> Vec<f32> {
    let duration = match sound {
        Horn => HORN_SECONDS * 1000,
        Whistle => 1800,
        Accept => 92,
        Ping => 165,
        Reject => 168,
        Rifle | Hull | Energy | Melee | Hit | Miss => 360,
        Cannon | Artillery | Explosion => 1000,
        _ => 720,
    };
    let mut c = Clip {
        pcm: vec![0.; duration * RATE / 1000],
        seed: 337 + take as u32 * 101 + sound as u32,
        pitch: if sound.alert() || sound.ui() {
            1.
        } else {
            [1., 0.93, 1.08][take]
        },
    };
    match sound {
        Rifle | Hull | Energy => {
            // Three different actions. The high-rate rifle has a shorter
            // double crack, the hull gun has a much heavier bolt and report.
            let (roll, upper, cycle) = match sound {
                Hull => (67., 139., 52),
                Rifle => (46., 242., 37),
                _ => (39., 193., 27),
            };
            c.blast(upper, roll);
            if sound == Energy {
                c.noise(7, 5., 440., 3900., 0.78);
                c.pressure(8, 1.4, 0.62);
            }
            // Loose clatter after the shot, with a little variation in timing.
            let bolt = cycle + take * 3;
            c.noise(bolt, 3., 580., 4100., 0.31);
            c.noise(bolt + 8, 9., 125., 1030., 0.33);
            c.noise(bolt + 10, 3., 1350., 4900., 0.14);
        }
        Cannon | Artillery | Lance => {
            let (roll, upper, echo) = match sound {
                Cannon => (171., 95., 93),
                Artillery => (223., 79., 161),
                _ => (128., 115., 69),
            };
            c.blast(upper, roll);
            // A separate slap off the terrain and a distant diffuse return.
            // The heavier high-velocity guns have a sharper second report.
            if sound == Lance {
                c.noise(11, 9., 290., 5100., 0.86);
                c.pressure(12, 2.2, 0.82);
            }
            c.noise(19, 56., 88., 415., 0.81);
            c.noise(echo + 3 * take, 84., 48., 550., 0.48);
            c.noise(echo + 26, 121., 38., 170., 0.56);
        }
        Launcher | Missile | Flamer => {
            if sound != Flamer {
                c.blast(155., 69.);
            }
            // Motor exhaust rises out of the launch, then recedes.
            let burn = if sound == Missile { 186. } else { 112. };
            c.noise(0, burn, 49., 209., 0.81);
            c.noise(14, burn, 106., 900., 0.63);
            c.noise(32, burn * 0.7, 830., 4100., 0.31);
            if sound == Missile {
                c.noise(64, burn, 85., 514., 0.55);
            }
        }
        Mortar => {
            c.pressure(0, 2.9, 1.27);
            c.noise(0, 11., 180., 2500., 0.81);
            c.noise(2, 39., 84., 311., 1.28);
            c.noise(8, 106., 41., 98., 1.42);
            c.noise(54, 87., 60., 560., 0.35);
        }
        Bomb => {
            // Release latch and displaced air. Detonation uses the observed impact.
            c.pressure(0, 1.9, 0.62);
            c.noise(0, 9., 360., 3150., 0.84);
            c.noise(6, 39., 90., 462., 0.97);
            c.noise(29, 141., 46., 198., 0.78);
            c.noise(44, 115., 210., 1130., 0.27);
        }
        Melee | Hit => {
            c.pressure(0, 2., 1.28);
            c.noise(0, 12., 360., 4700., 0.94);
            c.noise(2, 33., 82., 517., 1.);
            c.noise(5, 76., 44., 119., 1.15);
            // Brief, inharmonic plate resonance.
            for hz in [226., 391., 647.] {
                c.tone(2, if sound == Melee { 74. } else { 29. }, hz, 0.14);
            }
            c.noise(41 + 4 * take, 14., 710., 3100., 0.27);
        }
        Miss => {
            c.noise(0, 53., 47., 278., 1.);
            c.noise(5, 31., 75., 770., 0.48);
            for i in [12, 34, 53, 97, 145] {
                c.noise(i, 8., 680., 3100., 0.15);
            }
        }
        Glance => {
            c.noise(0, 9., 640., 5400., 1.);
            c.noise(1, 32., 96., 380., 0.84);
            for hz in [445., 837., 1387.] {
                c.tone(1, 38., hz, 0.19);
            }
            c.noise(17, 28., 1200., 4150., 0.30);
            c.noise(50, 13., 370., 1560., 0.29);
        }
        Explosion | Intercept => {
            let ground = sound == Explosion;
            c.blast(
                if ground { 85. } else { 121. },
                if ground { 212. } else { 135. },
            );
            c.noise(7, 94., 109., 795., 0.85);
            if ground {
                c.noise(30, 198., 32., 126., 1.15);
                c.pressure(106 + 5 * take, 3.7, 0.62);
                c.noise(111, 136., 42., 192., 0.83);
            }
            for i in [79, 119, 164, 253, 378] {
                c.noise(i + 2 * take, 14., 820., 4800., 0.27);
            }
        }
        Ping => {
            // A soft radio tick with a brief, glassy resonance.
            c.noise(0, 5., 820., 4500., 0.28);
            c.tone(1, 37., 1040., 0.44);
            c.tone(1, 12., 2370., 0.15);
        }
        Accept => {
            // Short spring travel, then a light detent seating in its slot.
            c.noise(0, 4., 560., 4050., 0.43);
            c.noise(1, 9., 240., 1010., 0.64);
            c.tone(2, 11., 1220., 0.13);
            c.noise(24, 4., 980., 4620., 0.36);
            c.tone(24, 14., 1730., 0.13);
        }
        Reject => {
            // A heavier catch hitting a stop twice, with a dull case knock.
            for at in [0, 74] {
                c.noise(at, 6., 68., 590., 0.92);
                c.noise(at, 7., 340., 1780., 0.36);
                c.tone(at, 19., 245., 0.23);
                c.tone(at, 14., 438., 0.11);
            }
        }
        Horn => c.war_horn(),
        Whistle => {
            for (i, sample) in c.pcm.iter_mut().enumerate() {
                let t = i as f32 / RATE as f32;
                let env = ((t / 0.09).min(1.) * ((1.55 - t) / 0.55).clamp(0., 1.)).powi(2);
                let phase = TAU * c.pitch * (t + 0.003 * (-t * 9.).exp());
                for hz in [196., 246.94, 293.66] {
                    *sample += env
                        * ((phase * hz).sin()
                            + 0.35 * (phase * hz * 2.).sin()
                            + 0.16 * (phase * hz * 3.).sin());
                }
            }
            c.noise(0, 400., 380., 2800., 0.21);
        }
        Warning | Loss => {
            let notes = if sound == Warning {
                [554., 830.]
            } else {
                [622., 370.]
            };
            for (i, hz) in notes.into_iter().enumerate() {
                c.tone(i * 142, 98., hz, 0.7);
                c.tone(i * 142, 63., hz * 2., 0.17);
            }
        }
    }
    if !sound.alert() && !sound.ui() {
        // Filter the returns so a close crack has one distinct leading edge.
        let dry = c.pcm.clone();
        for (delay, amount) in [
            (43 + take, 0.19),
            (81 + take * 4, 0.12),
            (149 + take * 7, 0.08),
        ] {
            let offset = delay * RATE / 1000;
            let mut echo = 0.;
            for i in offset..c.pcm.len() {
                echo += 0.15 * (dry[i - offset] - echo);
                c.pcm[i] += echo * amount;
            }
        }
        match sound {
            Cannon | Artillery | Explosion => c.body(74., 1.64),
            Lance | Mortar | Intercept => c.body(90., 1.27),
            Launcher | Missile | Hull => c.body(111., 0.64),
            Rifle | Energy => c.body(145., 0.58),
            _ => (),
        }
        // Control the rare coincident spikes and keep subsonic energy out
        // of the mix before matching the level of each take.
        let mut dc = 0.;
        let k = 1. - (-TAU * 28. / RATE as f32).exp();
        for x in &mut c.pcm {
            *x = (*x * 1.24).tanh();
            dc += k * (*x - dc);
            *x -= dc;
        }
    }
    for (i, v) in c.pcm.iter_mut().rev().take(RATE / 25).enumerate() {
        *v *= i as f32 * 25. / RATE as f32;
    }
    // Preserve peaks and leave space for overlapping sources.
    let peak = c.pcm.iter().map(|x| x.abs()).fold(0., f32::max);
    let target = match sound {
        Horn => 0.94,
        Accept | Ping => 0.25,
        Reject => 0.31,
        Warning | Loss => 0.38,
        Explosion | Cannon | Artillery => 0.96,
        Hull | Rifle | Energy | Miss | Bomb => 0.39,
        _ => 0.65,
    };
    for sample in &mut c.pcm {
        *sample *= target / peak;
    }
    c.pcm
}

pub struct Bank(Vec<Vec<f32>>);

impl Default for Bank {
    fn default() -> Self {
        Self(
            SOUNDS
                .into_iter()
                .flat_map(|sound| (0..TAKES).map(move |take| render(sound, take)))
                .collect(),
        )
    }
}

impl Bank {
    pub fn clip(&self, sound: Sound, seed: u32) -> &[f32] {
        &self.0[sound as usize * TAKES + seed as usize % TAKES]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn war_horn_sustains_bass_with_audible_upper_harmonics_and_a_fading_tail() {
        let pcm = render(Horn, 0);
        assert!(pcm.len() >= RATE * 3);
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
        let held = &pcm[RATE / 4..2 * RATE];
        for block in held.as_chunks::<{ RATE / 4 }>().0 {
            assert!(energy(block) > 0.015, "weak sustain");
        }
        let mut bass = 0.;
        let mut treble = 0.;
        let (mut low, mut band, mut mids) = (0., 0., 0.);
        for &x in held {
            let k = 1. - (-TAU * 105. / RATE as f32).exp();
            low += k * (x - low);
            band += k * (low - band);
            mids += (1. - (-TAU * 350. / RATE as f32).exp()) * (x - mids);
            bass += band * band;
            treble += (x - mids).powi(2);
        }
        let total = energy(held) * held.len() as f32;
        assert!(bass / total > 0.22, "lost bass");
        assert!(treble / total > 0.09, "lost brass harmonics");
        assert!(energy(&pcm[pcm.len() - RATE / 5..]) < energy(held) * 0.02);
    }

    #[test]
    fn gunfire_has_low_body_and_a_short_distinct_crack() {
        // Measure the energy left after a pair of 240 Hz low passes.
        // A sample peak or a louder master gain cannot satisfy this test.
        for sound in [
            Rifle, Hull, Energy, Cannon, Lance, Mortar, Artillery, Explosion,
        ] {
            for take in 0..TAKES {
                let pcm = render(sound, take);
                let (mut first, mut second) = (0., 0.);
                let (mut bass, mut total, mut attack) = (0., 0., 0.);
                let k = 1. - (-TAU * 240. / RATE as f32).exp();
                for (i, x) in pcm.iter().enumerate() {
                    first += k * (x - first);
                    second += k * (first - second);
                    bass += second * second;
                    total += x * x;
                    if i < RATE / 80 {
                        attack += (x - first).powi(2);
                    }
                }
                let body = bass / total;
                let minimum = if sound.heavy() { 0.38 } else { 0.16 };
                assert!(body > minimum, "{sound:?} #{take} low band {body:.3}");
                assert!(
                    attack / total > 0.006,
                    "{sound:?} #{take} lost its initial crack"
                );
            }
        }
    }

    #[test]
    fn bastion_guns_have_distinct_reproducible_attacks() {
        let main = family("sdf_cannon_120mm").unwrap();
        let hull = family("sdf_heavy_auto_cannon_hull").unwrap();
        let pcm = render(main, 0);
        assert!(pcm.iter().any(|&x| x.abs() > 0.5));
        assert_eq!(pcm, render(main, 0));
        assert_ne!(pcm[..480], render(hull, 0)[..480]);
        for i in 0..TAKES {
            assert_ne!(render(hull, i), render(hull, (i + 1) % TAKES));
        }
    }
    #[test]
    fn every_take_has_headroom_and_a_quiet_tail() {
        let bank = Bank::default();
        for (i, sound) in SOUNDS.iter().enumerate() {
            assert_eq!(i, *sound as usize);
            for seed in 0..TAKES as u32 {
                let pcm = bank.clip(*sound, seed);
                assert!(pcm.iter().all(|x| x.abs() < 1.));
                assert!(pcm.iter().any(|x| x.abs() > 0.2));
                assert_eq!(pcm.last(), Some(&0.));
            }
        }
    }
}
