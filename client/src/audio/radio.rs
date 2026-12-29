//! One centred radio channel for the local player's crews, independent of the camera.
use super::{Game, RATE, catalog};
use crate::{feedback::CombatVoice, order_feedback::OrderVoice};
use lewton::inside_ogg::OggStreamReader;
use serde::Deserialize;
use std::{
    collections::{HashMap, VecDeque},
    io::Cursor,
    sync::LazyLock,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    Copy,
    Move,
    Attack,
    UnderFire,
    Kill,
    Veteran,
    Elite,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Call {
    kind: usize,
    faction: &'static str,
    event: Event,
}

impl Call {
    pub fn current(g: &Game) -> Option<Self> {
        let (kind, event) = if let Some((kind, line)) = g.feedback.voice {
            (
                kind,
                match line {
                    CombatVoice::Kill => Event::Kill,
                    CombatVoice::UnderFire => Event::UnderFire,
                    CombatVoice::Veteran => Event::Veteran,
                    CombatVoice::Elite => Event::Elite,
                },
            )
        } else {
            let (kind, line) = g.order_feedback.voice?;
            (
                kind,
                match line {
                    OrderVoice::Move => Event::Move,
                    OrderVoice::Attack => Event::Attack,
                    OrderVoice::Copy => Event::Copy,
                },
            )
        };
        // Shared supply units and the armoured train take their deploying division's voice.
        let id = &catalog().units[kind].id;
        let faction = if id.starts_with("sdf_") {
            "sdf"
        } else if id.starts_with("vanguard_") {
            "vanguard"
        } else {
            &catalog().divisions[g.deck().division].faction
        };
        Some(Self {
            kind,
            faction,
            event,
        })
    }
}

#[derive(Deserialize)]
struct Crew {
    id: String,
    faction: String,
    speaker: String,
    #[serde(rename = "accent")]
    _accent: String,
    #[serde(flatten)]
    lines: HashMap<Event, Vec<String>>,
}

static CREWS: LazyLock<Vec<Crew>> = LazyLock::new(|| {
    serde_json::from_slice(include_bytes!("../../voices/bank.json")).expect("embedded voice bank")
});
static INDEX: LazyLock<HashMap<String, [usize; 2]>> = LazyLock::new(|| {
    serde_json::from_slice(include_bytes!("../../voices/index.json")).expect("embedded voice index")
});
static PACK: &[u8] = include_bytes!("../../voices/pack.bin");

// Decode just the chosen take on the audio worker. Linear interpolation doubles
// the sample rate and keeps the previous sample across Vorbis packet boundaries.
fn decode(id: &str) -> Option<VecDeque<f32>> {
    let &[offset, length] = INDEX.get(id)?;
    let bytes = PACK.get(offset..offset.checked_add(length)?)?;
    let mut ogg = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let header = &ogg.ident_hdr;
    if header.audio_channels != 1 || header.audio_sample_rate as usize != RATE / 2 {
        return None;
    }
    let mut pcm = VecDeque::new();
    let mut previous = 0.;
    while let Some(packet) = ogg.read_dec_packet_itl().ok()? {
        for sample in packet {
            let x = f32::from(sample) / 32768.;
            pcm.push_back((previous + x) * 0.5);
            pcm.push_back(x);
            previous = x;
        }
    }
    (!pcm.is_empty()).then_some(pcm)
}

#[derive(Default)]
pub(super) struct Radio {
    playing: VecDeque<f32>,
    pending: Option<Call>,
    gap: usize,
    warning_hold: usize,
    kill_hold: usize,
    next: HashMap<Call, usize>,
    volume: f32,
}

impl Radio {
    pub fn volume(&mut self, value: u8) {
        self.volume = value as f32 * 0.01;
        if value == 0 {
            self.playing.clear();
            self.pending = None;
            self.gap = 0;
        }
    }

    fn next_clip(&mut self, call: Call) -> Option<&'static str> {
        let id = &catalog().units[call.kind].id;
        let crew = CREWS
            .iter()
            .find(|c| c.id == *id && c.faction == call.faction)?;
        let clips = crew.lines.get(&call.event)?;
        let next = self.next.entry(call).or_default();
        let clip = clips.get(*next)?;
        if clip.split_once('/')?.0 != crew.speaker {
            return None;
        }
        *next = (*next + 1) % clips.len();
        Some(clip)
    }

    pub fn start(&mut self, call: Call) {
        use Event::*;
        match call.event {
            UnderFire if self.warning_hold > 0 => return,
            Kill if self.kill_hold > 0 => return,
            _ => {}
        }
        if !self.playing.is_empty() || self.gap > 0 {
            // Keep at most one report. Never replay a burst of old orders.
            match call.event {
                Veteran | Elite => self.pending = Some(call),
                UnderFire
                    if self.playing.len() < RATE
                        && self.pending.is_none_or(|report| report.event == Kill) =>
                {
                    self.pending = Some(call);
                }
                // A hit just after an order often lands in the quiet radio gap.
                Kill if self.playing.is_empty() && self.pending.is_none() => {
                    self.pending = Some(call);
                }
                _ => {}
            }
            return;
        }
        if let Some(pcm) = self.next_clip(call).and_then(decode) {
            self.playing = pcm;
            match call.event {
                UnderFire => self.warning_hold = RATE * 5,
                Kill => self.kill_hold = RATE * 4,
                _ => {}
            }
        }
    }

    pub fn level(&self) -> f32 {
        if self.playing.is_empty() {
            0.
        } else {
            self.volume
        }
    }

    pub fn sample(&mut self) -> f32 {
        self.warning_hold = self.warning_hold.saturating_sub(1);
        self.kill_hold = self.kill_hold.saturating_sub(1);
        if let Some(sample) = self.playing.pop_front() {
            if self.playing.is_empty() {
                self.gap = RATE / 3;
            }
            return sample * self.volume;
        }
        self.gap = self.gap.saturating_sub(1);
        if self.gap == 0
            && let Some(call) = self.pending.take()
        {
            self.start(call);
        }
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Action, Instant, Output, Room, mpsc};
    #[cfg(feature = "playtest")]
    use super::super::{OfflineMixer, Response};
    use super::*;
    use std::collections::HashSet;
    use std::hash::{DefaultHasher, Hasher};

    fn kind(id: &str) -> usize {
        catalog().units.iter().position(|u| u.id == id).unwrap()
    }

    fn first_take(call: Call) -> VecDeque<f32> {
        decode(Radio::default().next_clip(call).unwrap()).unwrap()
    }

    #[test]
    fn shared_logistics_follow_the_local_division() {
        let mut game = Game::default();
        game.launch(Room::Practice);
        let owner = game.team();
        let mut required = HashSet::new();
        for faction in ["sdf", "vanguard"] {
            game.view.state.decks[owner].division = catalog()
                .divisions
                .iter()
                .position(|d| d.faction == faction)
                .unwrap();
            for (kind, unit) in catalog().units.iter().enumerate() {
                game.order_feedback.voice = Some((kind, OrderVoice::Move));
                let call = Call::current(&game).unwrap();
                let expected =
                    if unit.id.starts_with("support_") || unit.id == "works_armoured_train" {
                        faction
                    } else {
                        unit.id.split_once('_').unwrap().0
                    };
                assert_eq!(call.faction, expected, "{}", unit.id);
                required.insert((kind, expected));
                assert!(Radio::default().next_clip(call).is_some(), "{}", unit.id);
            }
        }
        assert_eq!(required.len(), CREWS.len());
    }

    #[test]
    fn every_crew_has_its_own_speaker() {
        let mut speakers = HashSet::new();
        let cast: serde_json::Value =
            serde_json::from_str(include_str!("../../../tools/voices/actors.json")).unwrap();
        for crew in CREWS.iter() {
            assert_eq!(cast[&crew._accent]["faction"], crew.faction);
            let speaker = &crew.speaker;
            assert!(speaker.split('_').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            }));
            assert!(speakers.insert(speaker), "{} reuses {speaker}", crew.id);
        }
    }

    #[test]
    fn every_unit_has_a_faction_cast_and_rotates_distinct_takes_for_each_event() {
        use Event::*;
        let events = [Copy, Move, Attack, UnderFire, Kill, Veteran, Elite];
        let mut referenced = HashSet::new();
        for crew in CREWS.iter() {
            let mut radio = Radio::default();
            for event in events {
                let lines = &crew.lines[&event];
                assert!((1..=3).contains(&lines.len()));
                let call = Call {
                    kind: kind(&crew.id),
                    faction: &crew.faction,
                    event,
                };
                for clip in lines {
                    let chosen = radio.next_clip(call).unwrap();
                    assert_eq!(chosen, clip);
                    assert_eq!(chosen.split_once('/').unwrap().0, crew.speaker);
                    assert!(INDEX.contains_key(chosen), "{chosen}");
                    assert!(referenced.insert(chosen), "shared clip {chosen}");
                }
                assert_eq!(radio.next_clip(call), Some(lines[0].as_str()));
            }
        }
        assert_eq!(referenced.len(), INDEX.len());
    }

    #[test]
    fn packed_ranges_cover_every_byte_and_decode_to_audible_mono() {
        let mut entries: Vec<_> = INDEX.iter().collect();
        entries.sort_unstable_by_key(|(_, range)| range[0]);
        let mut position = 0;
        let mut recordings = HashMap::new();
        for (id, &[offset, length]) in entries {
            assert_eq!(offset, position, "{id}");
            position += length;
            let pcm = decode(id).unwrap_or_else(|| panic!("invalid clip {id}"));
            assert!(pcm.iter().any(|x| x.abs() > 0.001), "silent clip {id}");
            // Distinct Ogg headers can conceal the same recording.
            let mut hash = DefaultHasher::new();
            for sample in pcm {
                hash.write_u32(sample.to_bits());
            }
            if let Some(other) = recordings.insert(hash.finish(), id) {
                panic!("{id} and {other} play identical audio");
            }
        }
        assert_eq!(position, PACK.len());
    }

    #[test]
    fn kill_during_a_radio_gap_plays_once_without_delaying_an_incoming_warning() {
        let kill = Call {
            kind: kind("sdf_bastion_mbt"),
            faction: "sdf",
            event: Event::Kill,
        };
        let mut radio = Radio {
            gap: 1,
            ..Radio::default()
        };
        radio.start(kill);
        radio.sample();
        assert!(!radio.playing.is_empty());
        assert!(radio.playing == first_take(kill));
        radio.start(kill);
        assert_eq!(radio.pending, None);

        let mut radio = Radio {
            gap: 1,
            ..Radio::default()
        };
        let warning = Call {
            event: Event::UnderFire,
            ..kill
        };
        radio.start(kill);
        radio.start(warning);
        radio.sample();
        assert!(radio.playing == first_take(warning));
    }

    #[test]
    fn rapid_orders_do_not_interrupt_speech_and_a_promotion_can_follow_it() {
        let mut radio = Radio::default();
        let tank = Call {
            kind: kind("sdf_bastion_mbt"),
            faction: "sdf",
            event: Event::UnderFire,
        };
        radio.start(tank);
        let first = radio.playing.clone();
        assert!(!first.is_empty());
        for _ in 0..10 {
            radio.start(Call {
                event: Event::Attack,
                ..tank
            });
            radio.start(tank);
        }
        assert!(radio.playing == first && radio.pending.is_none());
        let promotion = Call {
            kind: kind("vanguard_recon"),
            faction: "vanguard",
            event: Event::Veteran,
        };
        radio.start(promotion);
        assert!(radio.playing == first);
        for _ in 0..first.len() + RATE / 3 {
            radio.sample();
        }
        assert!(radio.playing == first_take(promotion));
        assert!(!radio.playing.is_empty() && radio.pending.is_none());
    }

    #[test]
    fn combat_reports_reach_the_live_queue_without_effects_and_stop_in_replay() {
        let mut game = Game::default();
        game.launch(Room::Practice);
        game.perform(Action::Starter);
        game.perform(Action::Vote);
        game.settings.score = 0;
        game.settings.ambience = 0;
        game.settings.effects = 0;
        let owner = game.team();
        game.feedback.update(&game.view.state, owner, 0.);
        let sim = game.sim.as_mut().unwrap();
        let crew = sim
            .units
            .iter_mut()
            .find(|u| u.owner == owner && u.present())
            .unwrap();
        let kind = crew.kind;
        crew.kills += 1;
        sim.tick += 1;
        game.sync();
        game.feedback.update(&game.view.state, owner, 0.);
        let mut output = Output::default();
        let (tx, rx) = mpsc::channel();
        output.dispatch(&game, Instant::now(), move |inbox, _, _, _| {
            tx.send(inbox).unwrap();
        });
        let inbox = rx.recv().unwrap();
        let event = inbox.try_recv().unwrap();
        assert!(event.cues.is_empty());
        assert!(matches!(event.call, Some(Call { kind: k, event: Event::Kill, .. }) if k == kind));
        game.history.cursor = Some(0);
        assert!(output.collect(&game).1.is_none());
        assert_ne!(event.generation, output.generation);
    }

    #[cfg(feature = "playtest")]
    #[test]
    fn a_live_order_plays_once_even_with_effects_muted() {
        let mut game = Game::default();
        game.launch(Room::Practice);
        game.perform(Action::Starter);
        game.perform(Action::Vote);
        game.settings.master = 100;
        game.settings.voices = 100;
        game.settings.effects = 0;
        game.settings.ambience = 0;
        game.settings.score = 0;
        let mut mixer = OfflineMixer::default();
        let silent = |frame: &[[i16; 2]]| frame.iter().flatten().all(|&x| x == 0);
        assert!(silent(&mixer.frame(&game)));
        let unit = game
            .state()
            .units
            .iter()
            .find(|u| {
                u.owner == game.team() && u.present() && catalog().units[u.kind].category == "TNK"
            })
            .unwrap();
        game.selected = vec![unit.id];
        game.target([0., 0.], false, None);
        assert_eq!(game.order_feedback.new, Some(Response::Accepted));
        mixer.frame(&game);
        game.order_feedback.advance(0.04);
        assert!((0..10).any(|_| !silent(&mixer.frame(&game))));
        game.settings.voices = 0;
        assert!(silent(&mixer.frame(&game)));
        game.settings.voices = 100;
        assert!((0..90).all(|_| silent(&mixer.frame(&game))));
    }
}
