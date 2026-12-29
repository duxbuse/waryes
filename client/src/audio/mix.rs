//! Sample-domain mixing is independent of both the simulation rate and the
//! device writer. Use the same path for the listening test and the live game.
use super::{
    Source, View,
    synthesis::{Bank, RATE, Sound},
};
#[path = "atmosphere.rs"]
mod atmosphere;
pub use atmosphere::Scene;

const MAX_EFFECTS: usize = 22;

#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub source: Option<Source>,
    pub sound: Sound,
    pub seed: u32,
    pub pan: f32,
    pub gain: f32,
    pub priority: f32,
    pub distant: f32,
    pub sector: i32,
    pub interval_ms: usize,
}

impl Cue {
    fn levels(self) -> [f32; 2] {
        let pan = self.pan.clamp(-1., 1.) * 0.92;
        [1. - pan, 1. + pan].map(|power| (power * 0.5).sqrt() * self.gain)
    }

    fn cutoff(self) -> f32 {
        1. - self.distant * 0.86 - (self.distant - 0.84).max(0.) * 0.72
    }

    // Two equal-priority shots may still have different takes or stereo
    // positions. Break ties with the recorded cues, never arrival order.
    fn rank(&self, other: &Self) -> std::cmp::Ordering {
        self.priority
            .total_cmp(&other.priority)
            .then_with(|| self.gain.total_cmp(&other.gain))
            .then_with(|| self.seed.cmp(&other.seed))
            .then_with(|| (self.sound as u8).cmp(&(other.sound as u8)))
            .then_with(|| self.sector.cmp(&other.sector))
            .then_with(|| self.pan.total_cmp(&other.pan))
            .then_with(|| self.distant.total_cmp(&other.distant))
    }
}

struct Voice {
    cue: Cue,
    cursor: usize,
    level: [f32; 2],
    target: [f32; 2],
    cutoff: f32,
    filtered: f32,
}

#[derive(Default)]
pub struct Mix {
    pub(super) radio: super::radio::Radio,
    bank: Bank,
    view: View,
    voices: Vec<Voice>,
    atmosphere: atmosphere::Atmosphere,
    alert_hold: Option<(Sound, usize)>,
    order_hold: Option<(Sound, usize)>,
}

impl Mix {
    pub fn clear(&mut self) {
        self.radio = Default::default();
        self.voices.clear();
        self.atmosphere = atmosphere::Atmosphere::default();
        self.alert_hold = None;
        self.order_hold = None;
    }

    pub fn listen(&mut self, scene: Scene) {
        self.atmosphere.target = scene;
    }

    // Reposition active sounds as well as queued shots. A camera jump
    // must not keep playing a previous fight or duck music for it.
    pub fn follow(&mut self, view: View) {
        if self.view == view {
            return;
        }
        self.view = view;
        self.voices.retain_mut(|voice| {
            if !view.position(&mut voice.cue) {
                if voice.cursor == 0 {
                    return false;
                }
                voice.cue.gain = 0.;
                voice.cue.priority = 0.;
            }
            voice.target = voice.cue.levels();
            voice.cutoff = voice.cue.cutoff();
            true
        });
    }

    pub fn start(&mut self, mut cue: Cue) {
        if !self.view.position(&mut cue) {
            return;
        }
        let alert = cue.sound.alert();
        // The opening call can overlap urgent battlefield reports.
        if cue.sound == Sound::Horn {
            if self.voices.iter().any(|v| v.cue.sound == Sound::Horn) {
                return;
            }
        } else if alert {
            if let Some((previous, _)) = self.alert_hold
                && (previous == Sound::Loss || cue.sound != Sound::Loss)
            {
                return;
            }
            self.alert_hold = Some((cue.sound, RATE));
            self.voices
                .retain(|v| !matches!(v.cue.sound, Sound::Warning | Sound::Loss));
        } else if cue.sound.order() {
            // A denied order can interrupt a click. Never hide a refusal
            // under further confirmations from the same quick burst.
            if let Some((previous, _)) = self.order_hold
                && (previous == Sound::Reject || cue.sound == Sound::Accept)
            {
                return;
            }
            self.order_hold = Some((cue.sound, RATE / 5));
            self.voices.retain(|v| !v.cue.sound.order());
        }
        let mut count = 0;
        let mut quietest = f32::INFINITY;
        let mut victim = 0;
        let mut simultaneous = None;
        for (i, v) in self.voices.iter().enumerate() {
            if v.cue.sound.alert() != alert {
                continue;
            }
            if v.cue.sound == cue.sound
                && v.cue.sector == cue.sector
                && v.cursor < RATE * cue.interval_ms / 1000
            {
                if v.cursor == 0 {
                    // Only replace an attack that hasn't reached the speaker.
                    // A stronger later hit may cut through an older tail.
                    if !cue.rank(&v.cue).is_gt() {
                        return;
                    }
                    simultaneous = Some(i);
                } else if v.cue.priority >= cue.priority {
                    return;
                }
            }
            let importance = v.cue.priority / (1. + v.cursor as f32 * 16. / RATE as f32);
            if importance < quietest
                || (importance == quietest && v.cue.rank(&self.voices[victim].cue).is_lt())
            {
                victim = i;
                quietest = importance;
            }
            count += 1;
        }
        if let Some(index) = simultaneous {
            self.voices.swap_remove(index);
        } else if count >= MAX_EFFECTS {
            if quietest > cue.priority
                || (quietest == cue.priority && !cue.rank(&self.voices[victim].cue).is_gt())
            {
                return;
            }
            self.voices.swap_remove(victim);
        }
        self.voices.push(Voice {
            cue,
            cursor: 0,
            level: cue.levels(),
            target: cue.levels(),
            cutoff: cue.cutoff(),
            filtered: 0.,
        });
    }

    pub fn render(&mut self, out: &mut [[i16; 2]], levels: [u8; 3]) {
        self.render_with_music(out, levels, |_| [0.; 2]);
    }

    pub fn render_with_music(
        &mut self,
        out: &mut [[i16; 2]],
        [master, ambience, effects]: [u8; 3],
        mut score: impl FnMut(f32) -> [f32; 2],
    ) {
        if master == 0 {
            self.clear();
        } else if effects == 0 {
            self.voices.clear();
            self.alert_hold = None;
            self.order_hold = None;
        }
        for hold in [&mut self.alert_hold, &mut self.order_hold] {
            *hold = hold.and_then(|(sound, remaining)| {
                (remaining > out.len()).then(|| (sound, remaining - out.len()))
            });
        }
        let level = |v: u8| v.min(100) as f32 * 0.01;
        let (volume, bed, fx) = (level(master), level(ambience), level(effects));
        let mut duck = 1_f32;
        let mut background = 1_f32;
        let mut music_gain = 1_f32;
        if self.voices.iter().any(|v| v.cursor == 0) {
            // Sum in a stable order too, including volleys at the voice cap.
            self.voices.sort_unstable_by(|a, b| a.cue.rank(&b.cue));
        }
        for voice in &self.voices {
            let floor = if voice.cue.sound.alert() {
                duck = 0.56;
                0.21
            } else if voice.cue.gain > 0. && !voice.cue.sound.ui() && voice.cursor < RATE / 6 {
                0.48
            } else {
                continue;
            };
            background = background.min(floor);
            // Leave faint sounds alone. Ease into full ducking by 0.60,
            // just below a close shot at the default 70% effects level.
            // Use the strongest reduction so repeated quiet shots never stack.
            let t = ((voice.cue.gain * fx - 0.13) / (0.60 - 0.13)).clamp(0., 1.);
            let depth = t * t * (3. - 2. * t);
            music_gain = music_gain.min(floor + (1. - floor) * (1. - depth));
        }
        let speech = self.radio.level();
        music_gain = music_gain.min(1. - 0.68 * speech);
        duck = duck.min(1. - 0.32 * speech);
        // A camera jump must not cut a live pressure wave mid-sample.
        // Ramp from the last stereo levels over at most five milliseconds.
        let ramp = out.len().min(RATE / 200);
        for (index, frame) in out.iter_mut().enumerate() {
            let previous = (1. - (index + 1) as f32 / ramp as f32).max(0.);
            let mut stereo = self.atmosphere.sample(bed, fx, background);
            let music = score(music_gain);
            let line = self.radio.sample();
            stereo[0] += music[0] + line;
            stereo[1] += music[1] + line;
            for voice in &mut self.voices {
                let c = voice.cue;
                let pcm = self.bank.clip(c.sound, c.seed);
                if let Some(&x) = pcm.get(voice.cursor) {
                    voice.filtered += (x - voice.filtered) * voice.cutoff;
                    let sample = voice.filtered * fx * if c.sound.alert() { 1. } else { duck };
                    for (channel, value) in stereo.iter_mut().enumerate() {
                        let target = voice.target[channel];
                        let level = target + previous * (voice.level[channel] - target);
                        *value += level * sample;
                    }
                    if c.sound == Sound::Horn {
                        // Two early returns with opposite polarity widen the brass.
                        // Their 35 ms spacing keeps the 55 Hz bass near the centre.
                        let tap = |ms: usize| {
                            voice
                                .cursor
                                .checked_sub(RATE * ms / 1000)
                                .map_or(0., |i| pcm[i])
                        };
                        let side = (tap(43) - tap(78)) * 0.16 * fx * c.gain;
                        stereo[0] += side;
                        stereo[1] -= side;
                    }
                    voice.cursor += 1;
                }
            }
            *frame = stereo.map(|x| {
                // Soft knee, with a small fixed margin below full scale.
                let x = x * volume;
                let over = (x.abs() - 0.72).max(0.);
                let limited = x.abs().min(0.72) + 0.25 * over / (0.25 + over);
                (limited.copysign(x) * 32767.) as i16
            });
        }
        self.voices.retain_mut(|v| {
            v.level = v.target;
            v.cue.gain > 0. && v.cursor < self.bank.clip(v.cue.sound, v.cue.seed).len()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(sound: Sound, pan: f32) -> Cue {
        Cue {
            source: None,
            sound,
            seed: 0,
            pan,
            gain: 1.,
            priority: 1.,
            distant: 0.,
            sector: 0,
            interval_ms: 50,
        }
    }

    #[test]
    fn simultaneous_cannon_shots_choose_the_same_attack_in_every_order() {
        let mut mix = Mix::default();
        let mut reference = None;
        for order in [
            [1, 2, 3],
            [3, 2, 1],
            [2, 1, 3],
            [2, 3, 1],
            [3, 1, 2],
            [1, 3, 2],
        ] {
            mix.clear();
            for seed in order {
                let gain = 0.25 + 0.12 * seed as f32;
                mix.start(Cue {
                    seed,
                    gain,
                    priority: gain + 0.5,
                    distant: 0.2,
                    ..cue(Sound::Cannon, 0.)
                });
            }
            let mut pcm = vec![[0; 2]; RATE / 5];
            let attacks = mix.voices.len();
            mix.render(&mut pcm, [40, 0, 70]);
            let peak = pcm
                .iter()
                .flatten()
                .map(|x| x.unsigned_abs())
                .max()
                .unwrap();
            let rms =
                (pcm.iter().map(|x| (x[0] as f64).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
            println!("{order:?} attacks {attacks}, 200 ms RMS {rms:.1}, peak {peak}");
            if let Some(first) = &reference {
                assert!(first == &pcm, "same volley produced different samples");
            } else {
                reference = Some(pcm);
            }
            assert!(peak > 0);
        }
        assert_eq!(mix.voices.len(), 1);
        assert_eq!(mix.voices[0].cue.seed, 3);
    }

    #[test]
    fn ties_keep_other_sectors_families_and_later_attacks() {
        let mut mix = Mix::default();
        let shot = cue(Sound::Cannon, 0.);
        let mut render = |order: [u32; 2]| {
            mix.clear();
            for seed in order {
                mix.start(Cue { seed, ..shot });
            }
            mix.start(Cue {
                sector: 1,
                pan: 0.6,
                ..shot
            });
            mix.start(cue(Sound::Rifle, 0.));
            assert_eq!(mix.voices.len(), 3);
            let mut out = vec![[0; 2]; RATE / 20];
            mix.render(&mut out, [40, 0, 70]);
            mix.start(shot);
            assert_eq!(
                mix.voices.len(),
                4,
                "the next beat should retain its attack"
            );
            out
        };
        assert!(render([1, 2]) == render([2, 1]));
    }

    #[test]
    fn saturated_volley_selects_the_same_voices_and_samples() {
        let mut mix = Mix::default();
        let mut render = |reverse: bool| {
            mix.clear();
            for i in 0..128 {
                let n = if reverse { 127 - i } else { i };
                mix.start(Cue {
                    sector: n / 2,
                    seed: n as u32,
                    gain: 0.6,
                    ..cue(Sound::Hull, n as f32 / 64. - 1.)
                });
            }
            assert_eq!(mix.voices.len(), MAX_EFFECTS);
            let mut out = vec![[0; 2]; RATE / 10];
            mix.render(&mut out, [40, 0, 70]);
            let seeds: Vec<_> = mix.voices.iter().map(|v| v.cue.seed).collect();
            (seeds, out)
        };
        assert!(render(false) == render(true));
    }

    #[test]
    fn music_ducks_for_audible_combat_without_pumping_on_distant_fire() {
        let mut mix = Mix::default();
        let mut gain = |shots: &[(Sound, f32)], effects| {
            mix.clear();
            for (sector, &(sound, gain)) in shots.iter().enumerate() {
                mix.start(Cue {
                    sector: sector as i32,
                    gain,
                    ..cue(sound, 0.)
                });
            }
            let mut target = 0.;
            mix.render_with_music(&mut [[0; 2]; RATE / 100], [100, 100, effects], |level| {
                target = level;
                [0.; 2]
            });
            target
        };
        use Sound::*;
        assert_eq!(gain(&[], 100), 1.);
        assert_eq!(gain(&[(Cannon, 0.)], 100), 1.);
        assert_eq!(gain(&[(Cannon, 0.13); MAX_EFFECTS], 100), 1.);
        assert_eq!(gain(&[(Cannon, 1.), (Warning, 1.)], 1), 1.);
        assert_eq!(gain(&[(Accept, 1.), (Reject, 1.)], 100), 1.);
        let middle = gain(&[(Cannon, 0.5)], 70);
        assert!(middle > 0.48 && middle < 1.);
        assert_eq!(gain(&[(Cannon, 0.5); MAX_EFFECTS], 70), middle);
        assert_eq!(gain(&[(Cannon, 1.)], 70), 0.48);
        assert_eq!(gain(&[(Warning, 1.), (Cannon, 1.)], 70), 0.21);
        assert_eq!(gain(&[(Cannon, 1.), (Loss, 1.)], 100), 0.21);
    }

    #[test]
    fn a_command_burst_has_one_click_and_a_refusal_can_interrupt_it() {
        let mut mix = Mix::default();
        for _ in 0..32 {
            mix.start(cue(Sound::Accept, 0.));
        }
        let mut out = vec![[0; 2]; RATE / 10];
        assert_eq!(mix.voices.len(), 1);
        mix.render(&mut out, [100, 0, 100]);
        assert!(out.iter().any(|f| f[0] != 0));
        assert!(out.iter().all(|f| f[0] == f[1]));
        mix.start(cue(Sound::Accept, 0.));
        assert!(mix.voices.is_empty());
        mix.start(cue(Sound::Reject, 0.));
        mix.start(cue(Sound::Accept, 0.));
        assert_eq!(mix.voices.len(), 1);
        assert_eq!(mix.voices[0].cue.sound, Sound::Reject);
        mix.render(&mut out, [100, 0, 0]);
        mix.render(&mut out, [100, 0, 100]);
        assert!(out.iter().all(|f| *f == [0; 2]));
    }

    #[test]
    fn war_horn_has_stereo_reflections_and_a_strong_mono_signal() {
        let mut mix = Mix::default();
        mix.start(cue(Sound::Horn, 0.));
        let mut pcm = vec![[0; 2]; RATE];
        mix.render(&mut pcm, [75, 0, 85]);
        let mut mid = 0.;
        let mut sides = 0.;
        for [l, r] in pcm {
            mid += (l as f32 + r as f32).powi(2);
            sides += (l as f32 - r as f32).powi(2);
        }
        assert!(mid > 0.);
        assert!(
            (0.005..0.25).contains(&(sides / mid)),
            "stereo energy {}",
            sides / mid
        );
    }

    #[test]
    fn war_horn_keeps_playing_without_blocking_combat_alerts() {
        let mut mix = Mix::default();
        mix.start(cue(Sound::Horn, 0.));
        mix.start(cue(Sound::Warning, 0.));
        assert!(mix.voices.iter().any(|v| v.cue.sound == Sound::Warning));
        mix.start(cue(Sound::Loss, 0.));
        assert!(mix.voices.iter().any(|v| v.cue.sound == Sound::Loss));
        let mut pcm = vec![[0; 2]; RATE];
        mix.render(&mut pcm, [100, 0, 100]);
        assert_eq!(mix.voices.len(), 1);
        assert_eq!(mix.voices[0].cue.sound, Sound::Horn);
        assert!(pcm.iter().flatten().all(|x| x.unsigned_abs() < 31800));
        mix.render(&mut pcm, [100, 0, 0]);
        assert!(pcm.iter().flatten().all(|&x| x == 0));
    }

    #[test]
    fn a_warning_cannot_cover_a_loss_in_the_same_or_next_batch() {
        let mut mix = Mix::default();
        mix.start(cue(Sound::Warning, 0.));
        mix.start(cue(Sound::Loss, 0.));
        mix.start(cue(Sound::Warning, 1.));
        assert_eq!(mix.voices.len(), 1);
        assert_eq!(mix.voices[0].cue.sound, Sound::Loss);
        let mut next = vec![[0; 2]; RATE * 8 / 10];
        mix.render(&mut next, [100, 0, 100]);
        mix.start(cue(Sound::Warning, 1.));
        assert!(mix.voices.is_empty());
        mix.render(&mut next, [100, 0, 100]);
        mix.start(cue(Sound::Warning, 1.));
        assert_eq!(mix.voices.len(), 1);
    }

    #[test]
    fn an_empty_scene_never_plays_a_drone() {
        let mut mix = Mix::default();
        let mut out = [[0; 2]; RATE / 100];
        mix.render(&mut out, [100, 100, 0]);
        assert!(out.iter().flatten().all(|x| *x == 0));
    }

    #[test]
    fn wind_and_engines_have_independent_controls_and_leave_alert_slots_free() {
        let mut mix = Mix::default();
        let mut out = vec![[0; 2]; RATE / 2];
        let moving = Scene {
            wind: 1.,
            revs: 0.7,
            ground: [0.85, 0.34],
            ..Scene::default()
        };
        mix.listen(Scene::unpack(moving.pack()));
        mix.render(&mut out, [100, 0, 100]);
        let rms = |pcm: &[[i16; 2]], i: usize| {
            (pcm.iter().map(|f| (f[i] as f32).powi(2)).sum::<f32>() / pcm.len() as f32).sqrt()
        };
        assert!(rms(&out, 0) > 2. * rms(&out, 1));
        assert!(rms(&out, 0) > 125.);
        mix.render(&mut out, [100, 100, 0]);
        assert!(rms(&out, 0) > 75.);
        assert!(out.iter().any(|f| f[0] != f[1]));
        assert!(mix.voices.is_empty());
        mix.render(&mut out, [100, 0, 0]);
        assert!(out.iter().flatten().all(|x| *x == 0));
        mix.render(&mut out, [0, 100, 100]);
        assert!(out.iter().flatten().all(|x| *x == 0));
    }

    #[test]
    fn stereo_positions_mirror_and_duplicate_bursts_merge() {
        let mut mix = Mix::default();
        let mut render = |pan| {
            mix.clear();
            let mut frames = vec![[0; 2]; RATE / 10];
            mix.start(cue(Sound::Cannon, pan));
            mix.start(cue(Sound::Cannon, pan));
            assert_eq!(mix.voices.len(), 1);
            mix.render(&mut frames, [100, 0, 100]);
            frames
        };
        let left = render(-1.);
        let right = render(1.);
        assert!(left.iter().any(|f| f[0].abs() > f[1].abs()));
        assert!(
            left.iter()
                .zip(right)
                .all(|(l, r)| l[0] == r[1] && l[1] == r[0])
        );
        assert!(render(0.).iter().all(|f| f[0] == f[1]));
    }

    #[test]
    fn crowded_battle_reserves_warning_channels_limits_peaks_and_respects_mute() {
        let mut mix = Mix::default();
        for sector in 0..150 {
            mix.start(Cue {
                sector,
                ..cue(Sound::Hull, 0.)
            });
        }
        mix.start(cue(Sound::Warning, 0.));
        assert_eq!(mix.voices.len(), MAX_EFFECTS + 1);
        mix.start(cue(Sound::Loss, 0.));
        assert!(mix.voices.iter().any(|v| v.cue.sound == Sound::Loss));
        assert!(!mix.voices.iter().any(|v| v.cue.sound == Sound::Warning));
        mix.listen(Scene::unpack(u64::MAX));
        let mut out = vec![[0; 2]; RATE / 10];
        mix.render(&mut out, [255; 3]);
        assert!(out.iter().flatten().all(|x| x.unsigned_abs() < 31800));
        for levels in [[0, 100, 100], [100, 0, 0]] {
            mix.start(cue(Sound::Hit, 0.));
            mix.render(&mut out, levels);
            assert!(out.iter().flatten().all(|x| *x == 0));
            assert!(mix.voices.is_empty());
        }
    }
}
