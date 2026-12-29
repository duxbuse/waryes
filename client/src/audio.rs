//! The simulation and device never wait on one another. Only filtered
//! presentation reports and visible units can generate battlefield sound.
mod listener;
mod view;
use view::{Source, View};
mod mix;
mod music;
mod radio;
pub(super) use music::Playlist;
mod synthesis;
#[cfg(windows)]
mod windows;

use super::*;
use isle_rules::Outcome;
use mix::Mix;
use order_feedback::Response;
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    time::{Duration, Instant},
};
use synthesis::RATE;
pub(super) use synthesis::{Sound, family};

fn spatial(
    g: &Game,
    view: View,
    sound: Sound,
    pos: Point,
    seed: u32,
    selected: bool,
) -> Option<mix::Cue> {
    if sound.alert() || sound.ui() {
        let field = g.field_rect();
        let pan = (g.project(pos).x - field.center().x) * 2. / field.width().max(1.);
        return Some(mix::Cue {
            source: None,
            sound,
            seed,
            pan: pan.clamp(-1., 1.) * 0.5,
            gain: 1.,
            priority: 4.,
            distant: 0.,
            sector: 0,
            interval_ms: 220,
        });
    }
    let mut cue = mix::Cue {
        source: Some(Source { pos, selected }),
        sound,
        seed,
        pan: 0.,
        gain: 0.,
        priority: 0.,
        distant: 0.,
        sector: 0,
        interval_ms: 18 + (view.width() / 400.) as usize + 12 * g.speed.saturating_sub(1) as usize,
    };
    view.position(&mut cue).then_some(cue)
}

fn cues(g: &Game, view: View) -> Vec<mix::Cue> {
    let mut cues = Vec::new();
    if g.can_order()
        && let Some(sound) = match g.order_feedback.new {
            Some(Response::Accepted | Response::Queued) => Some(Sound::Accept),
            Some(Response::Rejected) => Some(Sound::Reject),
            Some(Response::Unconfirmed) | None => None,
        }
    {
        cues.push(mix::Cue {
            source: None,
            sound,
            seed: 0,
            pan: 0.,
            gain: 0.82,
            priority: 2.6,
            distant: 0.,
            sector: 0,
            interval_ms: 120,
        });
    }
    if g.feedback.horn {
        cues.push(mix::Cue {
            source: None,
            sound: Sound::Horn,
            seed: 0,
            pan: 0.,
            gain: 0.9,
            priority: 3.,
            distant: 0.,
            sector: 0,
            interval_ms: 500,
        });
    }
    for alert in &g.feedback.alerts {
        let sound = if alert.lost {
            Sound::Loss
        } else {
            Sound::Warning
        };
        cues.extend(spatial(g, view, sound, alert.pos, 0, true));
    }
    if g.history.cursor.is_none() && g.view.connected {
        for &pos in &g.feedback.new_pings {
            cues.extend(spatial(g, view, Sound::Ping, pos, 0, false));
        }
    }
    if !view.audible() {
        return cues;
    }
    if let Some(pos) = g.feedback.whistle {
        cues.extend(spatial(g, view, Sound::Whistle, pos, 0, false));
    }
    for event in &g.feedback.new {
        if let Some(shot) = event.source {
            let id = &catalog().units[shot.unit.kind].weapons[shot.slot].id;
            let sound = family(id).unwrap_or(Sound::Rifle);
            cues.extend(spatial(
                g,
                view,
                sound,
                shot.unit.pos,
                event.id,
                g.selected.contains(&shot.unit.id),
            ));
        }
        if let Some(hit) = event.impact {
            let sound = match hit.outcome {
                Outcome::Unaffected => continue,
                Outcome::Destroyed if hit.unit.is_some_and(|u| u.airborne) => Sound::Intercept,
                Outcome::Detonation { .. } | Outcome::Crash { .. } | Outcome::Destroyed => {
                    Sound::Explosion
                }
                Outcome::Miss if hit.unit.is_some_and(|u| u.airborne) => continue,
                Outcome::Miss => Sound::Miss,
                Outcome::Glance => Sound::Glance,
                Outcome::Penetration | Outcome::StructureHit => Sound::Hit,
            };
            cues.extend(spatial(
                g,
                view,
                sound,
                hit.pos,
                event.id,
                hit.unit.is_some_and(|u| g.selected.contains(&u.id)),
            ));
        }
    }
    cues
}

/// One stereo block per scripted 30 fps capture frame. The normal listener,
/// voice selection and limiter run without spawning an audio device.
#[cfg(feature = "playtest")]
#[derive(Default)]
pub(super) struct OfflineMixer {
    output: Output,
    mix: Mix,
    player: Option<music::Player>,
}

#[cfg(feature = "playtest")]
impl OfflineMixer {
    pub fn with_score() -> Self {
        Self {
            player: Some(music::Player::default()),
            ..Default::default()
        }
    }

    /// Keep the whole call even when the desktop capture runs below 30 fps.
    pub fn opening(&mut self, g: &Game) -> Vec<u8> {
        let mut pcm = vec![[0; 2]; RATE * synthesis::HORN_SECONDS];
        let attack = self.frame(g);
        pcm[..attack.len()].copy_from_slice(&attack);
        let levels = self.output.control.load(Ordering::Acquire).to_le_bytes();
        render(
            &mut self.mix,
            None,
            &g.playlist,
            levels,
            &mut pcm[attack.len()..],
        );
        pcm.into_iter()
            .flatten()
            .flat_map(i16::to_le_bytes)
            .collect()
    }

    pub fn frame(&mut self, g: &Game) -> [[i16; 2]; RATE / 30] {
        let epoch = self.output.generation;
        let (cues, call) = self.output.collect(g);
        if epoch != self.output.generation {
            self.mix.clear();
        }
        self.mix.follow(self.output.view());
        for cue in cues {
            self.mix.start(cue);
        }
        if let Some(call) = call {
            self.mix.radio.start(call);
        }
        self.mix.listen(mix::Scene::unpack(
            self.output.atmosphere.load(Ordering::Acquire),
        ));
        let levels = self.output.control.load(Ordering::Acquire).to_le_bytes();
        let mut block = [[0; 2]; RATE / 30];
        render(
            &mut self.mix,
            self.player.as_mut(),
            &g.playlist,
            levels,
            &mut block,
        );
        block
    }
}

struct Batch {
    when: Instant,
    generation: u8,
    cues: Vec<mix::Cue>,
    call: Option<radio::Call>,
}

impl Batch {
    fn fresh(&self, generation: u8) -> bool {
        self.generation == generation && self.when.elapsed() < Duration::from_millis(100)
    }
}

const QUEUE_DEPTH: usize = 4;
const RESERVED: [Sound; 2] = [Sound::Loss, Sound::Reject];

struct Inbox {
    camera: Arc<AtomicU64>,
    general: Receiver<Batch>,
    reserved: [Receiver<Batch>; RESERVED.len()],
}

impl Inbox {
    fn try_recv(&self) -> Result<Batch, TryRecvError> {
        for rx in &self.reserved {
            if let Ok(batch) = rx.try_recv() {
                return Ok(batch);
            }
        }
        self.general.try_recv()
    }
}

struct Worker {
    thread: std::thread::JoinHandle<()>,
    started: Instant,
    general: SyncSender<Batch>,
    reserved: [SyncSender<Batch>; RESERVED.len()],
    pending: [Option<Batch>; RESERVED.len()],
}

impl Worker {
    fn send(&mut self, batch: Batch) {
        if let Err(TrySendError::Full(batch)) = self.general.try_send(batch) {
            // A loss and a refusal can each get through a full combat queue.
            for cue in batch.cues {
                if let Some(i) = RESERVED.iter().position(|&s| s == cue.sound) {
                    self.pending[i] = Some(Batch {
                        when: batch.when,
                        generation: batch.generation,
                        cues: vec![cue],
                        call: None,
                    });
                }
            }
        }
    }

    fn flush(&mut self, generation: u8) {
        for (tx, slot) in self.reserved.iter().zip(&mut self.pending) {
            if let Some(batch) = slot.take()
                && batch.fresh(generation)
                && let Err(TrySendError::Full(batch)) = tx.try_send(batch)
            {
                // Retry on the next update. A stalled consumer may still
                // own a slot from the previous mute or round.
                *slot = Some(batch);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct RoundAudio {
    round: u32,
    phase: Phase,
    effects: bool,
    radio: bool,
}

#[derive(Default)]
pub(super) struct Output {
    worker: Option<Worker>,
    retry_at: Option<Instant>,
    failures: u32,
    control: Arc<AtomicU64>,
    atmosphere: Arc<AtomicU64>,
    camera: Arc<AtomicU64>,
    listener: listener::Listener,
    round: Option<RoundAudio>,
    replay_seek: Option<u32>,
    generation: u8,
}

pub(super) fn sound(g: Res<Game>, mut device: Local<Output>) {
    if cfg!(feature = "playtest") || std::env::var_os("STELLAR_SILENT").is_some() {
        return;
    }
    device.dispatch(&g, Instant::now(), play);
}

impl Output {
    fn failed(&mut self, now: Instant) {
        // A missing pacat or an immediately failing server must not cause
        // one thread and process launch per frame.
        self.retry_at = Some(now + Duration::from_millis(250 << self.failures));
        self.failures = (self.failures + 1).min(4);
    }

    fn dispatch(
        &mut self,
        g: &Game,
        now: Instant,
        run: impl FnOnce(Inbox, Arc<AtomicU64>, Arc<AtomicU64>, Playlist) + Send + 'static,
    ) {
        let (cues, call) = self.collect(g);
        if let Some(worker) = &self.worker {
            if worker.thread.is_finished() {
                // Discard everything from this writer, including its urgent
                // slots. Recovery starts with a completely fresh queue.
                self.worker = None;
                self.failed(now);
            } else if now.duration_since(worker.started) >= Duration::from_secs(5) {
                self.failures = 0;
            }
        }
        if self.worker.is_none() {
            let settings = g.settings;
            if self.retry_at.is_some_and(|at| now < at)
                || settings.master <= 0
                || (settings.score <= 0 && self.round.is_none())
            {
                return;
            }
            let (general, rx) = mpsc::sync_channel(QUEUE_DEPTH);
            let [(loss, loss_rx), (reject, reject_rx)] = RESERVED.map(|_| mpsc::sync_channel(1));
            let inbox = Inbox {
                camera: self.camera.clone(),
                general: rx,
                reserved: [loss_rx, reject_rx],
            };
            let control = self.control.clone();
            let atmosphere = self.atmosphere.clone();
            let tracks = g.playlist.clone();
            let Ok(thread) = std::thread::Builder::new()
                .name("audio".into())
                .spawn(move || run(inbox, control, atmosphere, tracks))
            else {
                self.failed(now);
                return;
            };
            self.worker = Some(Worker {
                thread,
                started: now,
                general,
                reserved: [loss, reject],
                pending: Default::default(),
            });
            self.retry_at = None;
        }
        if !cues.is_empty() || call.is_some() {
            self.send(cues, call);
        }
        if let Some(worker) = &mut self.worker {
            worker.flush(self.generation);
        }
    }

    fn collect(&mut self, g: &Game) -> (Vec<mix::Cue>, Option<radio::Call>) {
        let effects = if self.update(g) {
            cues(g, self.view())
        } else {
            Vec::new()
        };
        let call = if self.round.is_some_and(|round| round.radio) {
            radio::Call::current(g)
        } else {
            None
        };
        (effects, call)
    }

    fn send(&mut self, cues: Vec<mix::Cue>, call: Option<radio::Call>) {
        let batch = Batch {
            when: Instant::now(),
            generation: self.generation,
            cues,
            call,
        };
        if let Some(worker) = &mut self.worker {
            worker.send(batch);
        }
    }

    fn view(&self) -> View {
        View::unpack(self.camera.load(Ordering::Acquire))
    }

    fn update(&mut self, g: &Game) -> bool {
        let settings = g.settings;
        let replay_seek = g.history.active.as_ref().map(|_| g.history.seek_id);
        let playing = if replay_seek.is_some() {
            (!g.paused || !g.feedback.new.is_empty())
                && !g.options
                && !g.confirm
                && g.guide.is_none()
        } else {
            g.history.cursor.is_none()
                && g.view.connected
                && matches!(g.state().phase, Phase::Lobby | Phase::Playing)
        };
        let radio =
            replay_seek.is_none() && g.state().phase == Phase::Playing && settings.voices > 0;
        let live = g.field_open()
            && playing
            && settings.master > 0
            && (settings.effects > 0 || settings.ambience > 0 || radio);
        let round = live.then_some(RoundAudio {
            round: g.state().round,
            phase: g.state().phase,
            effects: settings.effects > 0,
            radio,
        });
        if self.round != round || self.replay_seek != replay_seek {
            self.generation = self.generation.wrapping_add(1);
            self.round = round;
            self.replay_seek = replay_seek;
            self.listener.reset();
        }
        let view = if live && settings.effects > 0 {
            View::new(g)
        } else {
            View::default()
        };
        self.camera.store(view.pack(), Ordering::Release);
        let scene = if live && g.state().phase == Phase::Playing {
            self.listener.hear(g, view).pack()
        } else {
            0
        };
        self.atmosphere.store(scene, Ordering::Release);
        // A stalled device can never delay a settings change behind queued fire.
        let volume = |v: i32| v.clamp(0, 100) as u8;
        self.control.store(
            u64::from_le_bytes([
                volume(settings.master),
                volume(settings.ambience),
                volume(settings.effects),
                self.generation,
                volume(settings.score),
                if live && radio {
                    volume(settings.voices)
                } else {
                    0
                },
                0,
                0,
            ]),
            Ordering::Release,
        );
        live && settings.effects > 0
    }
}

#[cfg(windows)]
fn play(rx: Inbox, control: Arc<AtomicU64>, atmosphere: Arc<AtomicU64>, tracks: Playlist) {
    if let Some(output) = windows::Device::open() {
        stream(output, rx, &control, &atmosphere, &tracks);
    }
}

#[cfg(not(windows))]
fn play(rx: Inbox, control: Arc<AtomicU64>, atmosphere: Arc<AtomicU64>, tracks: Playlist) {
    let Ok(mut child) = Command::new("pacat")
        .args([
            "--playback",
            "--raw",
            &format!("--rate={RATE}"),
            "--channels=2",
            "--format=s16le",
            "--latency-msec=35",
            "--client-name=Stellar Siege",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    if let Some(output) = child.stdin.take() {
        stream(output, rx, &control, &atmosphere, &tracks);
    }
    // A peer that closed its pipe may still be running. Ensure the worker
    // can terminate and reap it before the next retry.
    let _ = child.kill();
    let _ = child.wait();
}

fn render(
    mix: &mut Mix,
    player: Option<&mut music::Player>,
    tracks: &Playlist,
    levels: [u8; 8],
    block: &mut [[i16; 2]],
) {
    let [master, ambience, effects, _, score, voices, ..] = levels;
    mix.radio.volume(voices);
    let levels = [master, ambience, effects];
    if let Some(player) = player
        && master > 0
        && score > 0
    {
        player.select(tracks);
        let gain = score as f32 * 0.01;
        mix.render_with_music(block, levels, |background| {
            player.sample(tracks, background).map(|x| x * gain)
        });
    } else {
        mix.render(block, levels);
    }
}

const BLOCK: usize = RATE / 100;

fn stream(
    mut output: impl Write,
    rx: Inbox,
    control: &AtomicU64,
    atmosphere: &AtomicU64,
    tracks: &Playlist,
) {
    const PERIOD: Duration = Duration::from_millis(10);
    let mut mix = Mix::default();
    let mut player = music::Player::default();
    let mut generation = 0;
    let mut next = Instant::now();
    let mut batches = Vec::with_capacity(QUEUE_DEPTH + RESERVED.len());
    loop {
        for _ in 0..QUEUE_DEPTH + RESERVED.len() {
            match rx.try_recv() {
                Ok(batch) => batches.push(batch),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        // Read the generation after receiving, so a concurrent unmute
        // cannot make its first fresh cue look stale.
        let levels = control.load(Ordering::Acquire).to_le_bytes();
        let epoch = levels[3];
        if epoch != generation {
            mix.clear();
            generation = epoch;
        }
        mix.follow(View::unpack(rx.camera.load(Ordering::Acquire)));
        for batch in batches.drain(..) {
            if batch.fresh(generation) {
                for cue in batch.cues {
                    mix.start(cue);
                }
                if let Some(call) = batch.call {
                    mix.radio.start(call);
                }
            }
        }
        mix.listen(mix::Scene::unpack(atmosphere.load(Ordering::Acquire)));
        let mut frames = [[0; 2]; BLOCK];
        render(&mut mix, Some(&mut player), tracks, levels, &mut frames);
        let mut bytes = [0; 4 * BLOCK];
        for (target, sample) in bytes
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(frames.as_flattened())
        {
            *target = sample.to_le_bytes();
        }
        if output.write_all(&bytes).is_err() {
            return;
        }
        // WinMM paces writes by device completion. The pacat pipe can hold
        // 340 ms of old sound, so pace it here and skip missed deadlines.
        if !cfg!(windows) {
            let now = Instant::now();
            next = (next + PERIOD).max(now);
            std::thread::sleep(next - now);
        }
    }
}

#[cfg(test)]
mod resilience;

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{CombatEvent, CombatUnit, Impact, Launch};

    #[test]
    fn team_pings_sound_once_at_any_zoom_and_do_not_repeat_on_reconnect() {
        use isle_rules::{PingKind, TeamPing};

        let mut g = Game::default();
        g.launch(Room::Practice);
        let mut output = Output::default();
        let mut heard = |g: &mut Game| {
            g.feedback.update(&g.view.state, g.team(), 0.);
            output.update(g)
                && cues(g, View::default())
                    .iter()
                    .any(|c| c.sound == Sound::Ping && c.source.is_none())
        };
        g.view.state.pings.push(TeamPing {
            owner: 2,
            sender: 2,
            kind: PingKind::Attack,
            pos: [9000., 0.],
            age: 2,
        });
        assert!(heard(&mut g));
        assert!(!heard(&mut g));
        g.view.state.phase = Phase::Playing;
        g.view.state.pings[0].age = HZ;
        assert!(!heard(&mut g));
        g.view.state.pings[0].age = 0;
        assert!(heard(&mut g));
        g.history.cursor = Some(0);
        assert!(
            !cues(&g, View::default())
                .iter()
                .any(|c| c.sound == Sound::Ping)
        );
        g.history.cursor = None;
        g.feedback.disconnect();
        assert!(!heard(&mut g));
        g.settings.effects = 0;
        g.view.state.pings[0].kind = PingKind::ArtilleryHere;
        assert!(!heard(&mut g));
        g.settings.effects = 100;
        assert!(!heard(&mut g));
    }

    #[test]
    fn music_is_independent_in_the_menu_and_battle_and_both_mutes_are_immediate() {
        let mut game = Game::default();
        game.settings.effects = 0;
        game.settings.ambience = 0;
        game.settings.master = 80;
        game.settings.score = 90;
        let mut output = Output::default();
        let mut player = music::Player::default();
        let mut mix = Mix::default();
        let mut block = [[0; 2]; RATE / 10];
        let mut audible = |g: &Game| {
            assert!(!output.update(g));
            let levels = output.control.load(Ordering::Acquire).to_le_bytes();
            render(&mut mix, Some(&mut player), &g.playlist, levels, &mut block);
            block.iter().flatten().any(|&x| x != 0)
        };
        assert!(audible(&game));
        game.launch(Room::Practice);
        game.perform(Action::Vote);
        assert!(audible(&game));
        game.settings.master = 0;
        assert!(!audible(&game));
        game.settings.master = 80;
        game.settings.score = 0;
        assert!(!audible(&game));
        game.settings.score = 70;
        assert!(audible(&game));
    }

    #[test]
    fn only_current_confirmed_orders_and_refusals_reach_the_mixer() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let mut output = Output::default();
        assert!(output.update(&g));
        assert_eq!(output.atmosphere.load(Ordering::Relaxed), 0);
        g.perform(Action::Starter);
        assert_eq!(cues(&g, View::new(&g))[0].sound, Sound::Accept);
        g.order_feedback.advance(1. / 60.);
        assert!(cues(&g, View::new(&g)).is_empty());
        g.target([200_000., 0.], false, None);
        assert_eq!(cues(&g, View::new(&g))[0].sound, Sound::Reject);
        let previous = output.generation;
        g.settings.effects = 0;
        assert!(!output.update(&g));
        assert_ne!(output.generation, previous);
        g.order_feedback.advance(1. / 60.);
        g.settings.effects = 100;
        assert!(output.update(&g) && cues(&g, View::new(&g)).is_empty());
        g.order_feedback.record(Response::Unconfirmed, None);
        assert!(cues(&g, View::new(&g)).is_empty());
        g.order_feedback.reject(None);
        g.history.cursor = Some(0);
        assert!(!output.update(&g) && cues(&g, View::new(&g)).is_empty());
        g.history.cursor = None;
        g.view.connected = false;
        assert!(!output.update(&g) && cues(&g, View::new(&g)).is_empty());
        g.view.connected = true;
        g.perform(Action::Menu);
        assert!(g.order_feedback.new.is_none());
        g.order_feedback.reject(None);
        g.reset_round();
        assert!(g.order_feedback.new.is_none());
    }

    #[test]
    fn replay_outputs_only_crossed_shots_and_invalidates_queued_audio_on_seek() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.history(0.);
        g.view.state.tick = HZ / 2;
        g.view.state.combat.push(CombatEvent {
            id: 2,
            tick: HZ / 2,
            source: None,
            impact: Some(Impact {
                pos: [0., 0.],
                unit: None,
                outcome: Outcome::StructureHit,
            }),
        });
        g.history(0.);
        g.view.state.combat.clear();
        g.view.state.tick = 2 * HZ;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        g.zoom = g.zoom_for_width(800.);
        g.focus_point([0., 0.]);
        let mut output = Output::default();
        assert!(output.update(&g));
        g.history(0.125);
        assert!(output.update(&g));
        let hit = cues(&g, View::new(&g));
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].sound, Sound::Hit);
        let generation = output.generation;
        g.history(0.01);
        assert!(cues(&g, View::new(&g)).is_empty());
        g.perform(Action::Seek(-10));
        assert!(output.update(&g));
        assert_ne!(output.generation, generation);
        assert!(cues(&g, View::new(&g)).is_empty());
        g.perform(Action::Pause);
        assert!(!output.update(&g));
    }

    #[test]
    fn every_mounted_weapon_has_a_family() {
        for u in &catalog().units {
            for w in &u.weapons {
                assert!(family(&w.id).is_some(), "{}", w.id);
            }
        }
    }

    #[test]
    fn a_shootdown_and_its_crash_sound_once_each_at_distinct_positions() {
        use isle_rules::AircraftFall;
        let mut game = Game {
            room: Room::Practice,
            ..Default::default()
        };
        game.view.connected = true;
        game.zoom = game.zoom_for_width(800.);
        game.focus_point([0., 0.]);
        let fall = AircraftFall::new(2, 40, [-50., 0.], [85., 0.], 42.);
        let mut state = State {
            tick: fall.start + 2,
            falls: vec![fall],
            ..Default::default()
        };
        state.combat.push(CombatEvent {
            id: 100,
            tick: fall.start,
            source: None,
            impact: Some(Impact {
                pos: fall.origin,
                unit: Some(CombatUnit {
                    id: fall.id,
                    owner: 1,
                    kind: catalog().units.iter().position(|u| u.helicopter).unwrap(),
                    pos: fall.origin,
                    airborne: true,
                }),
                outcome: Outcome::Destroyed,
            }),
        });
        game.feedback.update(&state, 0, 0.);
        let first = cues(&game, View::new(&game));
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].sound, Sound::Intercept);
        assert!(first[0].pan < 0.);
        assert_eq!(game.feedback.burns[0].age, 2. / isle_rules::HZ as f32);
        state.tick = fall.landing - 1;
        game.feedback.update(&state, 0, 3.);
        assert!(game.feedback.burns[0].age < fall.duration());
        assert!(cues(&game, View::new(&game)).is_empty());
        state.tick = fall.landing;
        state.combat.push(CombatEvent {
            id: 101,
            tick: state.tick,
            source: None,
            impact: Some(Impact {
                pos: fall.touchdown(),
                unit: None,
                outcome: Outcome::Crash {
                    radius: AircraftFall::RADIUS,
                },
            }),
        });
        game.feedback.update(&state, 0, 0.);
        assert_eq!(game.feedback.burns.len(), 1);
        assert_eq!(game.feedback.burns[0].age, fall.duration());
        let landed = cues(&game, View::new(&game));
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0].sound, Sound::Explosion);
        assert!(landed[0].pan > 0.);
        game.feedback.update(&state, 0, 0.);
        assert!(cues(&game, View::new(&game)).is_empty());
    }

    #[test]
    fn launcher_and_impact_use_independent_positions_and_hidden_fire_has_no_muzzle() {
        let mut game = Game {
            room: Room::Practice,
            ..Default::default()
        };
        game.view.connected = true;
        game.zoom = game.zoom_for_width(800.);
        game.focus_point([0., 0.]);
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            pos: [-150., 0.],
            airborne: false,
        };
        let mut state = State::default();
        state.combat.push(CombatEvent {
            id: 1,
            tick: state.tick,
            source: Some(Launch::new(unit, 1)),
            impact: Some(Impact {
                pos: [150., 0.],
                unit: None,
                outcome: Outcome::StructureHit,
            }),
        });
        game.feedback.update(&state, 0, 0.);
        let first = cues(&game, View::new(&game));
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].sound, Sound::Hull);
        assert!(first[0].pan < 0.);
        game.feedback.update(&state, 0, 0.10);
        assert!(cues(&game, View::new(&game)).is_empty());
        game.feedback.update(&state, 0, 0.05);
        let impact = cues(&game, View::new(&game));
        assert_eq!(impact.len(), 1);
        assert_eq!(impact[0].sound, Sound::Hit);
        assert!(impact[0].pan > 0.);
        game.feedback.update(&state, 0, 0.);
        assert!(cues(&game, View::new(&game)).is_empty());
        state.combat[0].source = None;
        state.combat[0].id += 1;
        game.feedback.update(&state, 0, 0.);
        let second = cues(&game, View::new(&game));
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].pan, impact[0].pan);
        assert_eq!(second[0].sound, Sound::Hit);
    }

    #[test]
    fn full_device_queue_cannot_block_mute_or_delay_the_next_round() {
        let (tx, rx) = mpsc::sync_channel(1);
        let control = AtomicU64::new(u64::from_le_bytes([100, 0, 100, 1, 0, 0, 0, 0]));
        // Emulate a device stall inside write. The producer must still be
        // able to mute and change rounds, even after the queue fills.
        struct Sink<'a> {
            tx: SyncSender<Batch>,
            control: &'a AtomicU64,
            blocks: usize,
        }
        impl Write for Sink<'_> {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                let send = || {
                    self.tx.try_send(Batch {
                        when: Instant::now(),
                        generation: 1,
                        call: None,
                        cues: vec![mix::Cue {
                            source: None,
                            sound: Sound::Cannon,
                            seed: 0,
                            pan: -1.,
                            gain: 1.,
                            priority: 1.,
                            distant: 0.,
                            sector: 0,
                            interval_ms: 20,
                        }],
                    })
                };
                match self.blocks {
                    0 => assert!(send().is_ok()),
                    1 => {
                        assert!(bytes.as_chunks::<4>().0.iter().any(|b| {
                            i16::from_le_bytes([b[0], b[1]]).unsigned_abs()
                                > i16::from_le_bytes([b[2], b[3]]).unsigned_abs()
                        }));
                        assert!(send().is_ok() && send().is_err());
                        self.control.store(
                            u64::from_le_bytes([0, 0, 0, 2, 0, 0, 0, 0]),
                            Ordering::Release,
                        );
                    }
                    _ => {
                        assert!(bytes.iter().all(|x| *x == 0));
                        return Err(std::io::ErrorKind::BrokenPipe.into());
                    }
                }
                self.blocks += 1;
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        stream(
            Sink {
                tx,
                control: &control,
                blocks: 0,
            },
            Inbox {
                camera: Default::default(),
                general: rx,
                reserved: RESERVED.map(|_| mpsc::sync_channel(1).1),
            },
            &control,
            &AtomicU64::default(),
            &Playlist::default(),
        );
    }

    #[test]
    fn queued_combat_expires_after_a_stall_or_round_change() {
        let mut batch = Batch {
            when: Instant::now(),
            generation: 1,
            call: None,
            cues: vec![],
        };
        assert!(batch.fresh(1));
        assert!(!batch.fresh(2));
        batch.when -= Duration::from_millis(101);
        assert!(!batch.fresh(1));
    }
}
