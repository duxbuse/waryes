//! Visual time follows the displayed snapshot, including pauses and replay seeks.
use super::*;

pub(super) struct Sky {
    position: Vec3,
    pub sun: Color,
    pub illuminance: f32,
    pub ambient: Color,
    pub brightness: f32,
    pub haze: Color,
}

pub(super) const MENU: Sky = Sky {
    position: vec3(-55., 61., -41.),
    sun: Color::srgb(0.8, 0.86, 1.),
    illuminance: 3900.,
    ambient: Color::srgb(0.58, 0.68, 1.),
    brightness: 405.,
    haze: Color::srgba(0.23, 0.28, 0.37, 0.63),
};

const MORNING: Sky = Sky {
    position: vec3(-0.82, 0.43, -0.54),
    sun: Color::srgb(1., 0.79, 0.55),
    illuminance: 8600.,
    ambient: Color::srgb(0.60, 0.75, 1.),
    brightness: 550.,
    haze: Color::srgba(0.71, 0.69, 0.70, 0.38),
};

const NOON: Sky = Sky {
    position: vec3(0., 0.96, -0.28),
    sun: Color::srgb(1., 0.97, 0.91),
    illuminance: 5550.,
    ambient: Color::srgb(0.69, 0.83, 1.),
    brightness: 650.,
    haze: Color::srgba(0.48, 0.66, 0.83, 0.33),
};

const DUSK: Sky = Sky {
    position: vec3(0.82, 0.28, -0.54),
    sun: Color::srgb(1., 0.66, 0.43),
    illuminance: 7800.,
    ambient: Color::srgb(0.62, 0.67, 1.),
    brightness: 510.,
    haze: Color::srgba(0.50, 0.41, 0.56, 0.45),
};

impl Sky {
    pub fn pose(&self) -> Transform {
        Transform::from_translation(self.position).looking_at(Vec3::ZERO, Vec3::Y)
    }
}

fn progress(s: &State) -> f32 {
    match s.phase {
        Phase::Lobby => 0.,
        Phase::Playing => {
            // Either the clock or a points victory can end a match.
            let time = s.tick as f32 / s.duration() as f32;
            let [a, b] = s.scores;
            time.max(a.max(b) as f32 / s.goal() as f32).min(1.)
        }
        Phase::Finished => 1.,
    }
}

#[derive(Default)]
pub(super) struct Cycle {
    last: Option<(u32, f32)>,
}

impl Cycle {
    pub fn advance(&mut self, g: &Game) -> Option<Sky> {
        if !g.in_match() {
            return self.last.take().map(|_| MENU);
        }
        let s = g.state();
        let mut t = progress(s);
        if let Some((tick, previous)) = self.last {
            // Points arrive in batches. Limit the movement of long shadows
            // between live ticks, but snap to replay seeks and match results.
            if s.phase == Phase::Playing && g.history.active.is_none() && s.tick >= tick {
                let elapsed = (s.tick - tick) as f32 / HZ as f32;
                if elapsed < 1. {
                    t = t.min(previous + elapsed * 0.005);
                }
            }
        }
        let old = self.last.replace((s.tick, t));
        (old.map(|(_, value)| value) != Some(t)).then(|| sample(t))
    }
}

fn sample(t: f32) -> Sky {
    let horizon = if t < 0.5 { MORNING } else { DUSK };
    let high = (std::f32::consts::PI * t).sin().max(0.);
    Sky {
        position: horizon
            .position
            .lerp(NOON.position, 1. - (2. * t - 1.).abs()),
        sun: horizon.sun.mix(&NOON.sun, high),
        illuminance: horizon.illuminance.lerp(NOON.illuminance, high),
        ambient: horizon.ambient.mix(&NOON.ambient, high),
        brightness: horizon.brightness.lerp(NOON.brightness, high),
        haze: horizon.haze.mix(&NOON.haze, high),
    }
}

#[test]
fn daylight_moves_across_the_battlefield_and_peaks_at_midday() {
    let mut app = App::new();
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let duration = g.state().duration();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(g)
        .add_systems(Startup, setup)
        .add_systems(Update, animate);

    let mut sample = |tick| {
        app.world_mut().resource_mut::<Game>().view.state.tick = tick;
        app.update();
        let world = app.world_mut();
        let (light, pose) = world
            .query::<(&DirectionalLight, &Transform)>()
            .single(world)
            .unwrap();
        (pose.back(), light.illuminance)
    };
    let (morning, start) = sample(0);
    let (noon, peak) = sample(duration / 2);
    let (dusk, end) = sample(duration);
    assert!(morning.x < 0. && dusk.x > 0.);
    assert!(noon.y > morning.y && noon.y > dusk.y);
    assert!(peak * noon.y > start * morning.y && peak * noon.y > end * dusk.y);
}

#[test]
fn daylight_follows_the_leader_and_stops_at_dusk_even_on_an_early_finish() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let s = &mut g.view.state;
    s.phase = Phase::Lobby;
    assert_eq!(progress(s), 0.);
    s.phase = Phase::Playing;
    s.tick = s.duration() / 4;
    for team in 0..2 {
        s.scores = [0, 0];
        s.scores[team] = s.goal() / 2;
        assert!((progress(s) - 0.5).abs() < 1. / s.goal() as f32);
        s.scores[team] = s.goal() + 1;
        assert_eq!(progress(s), 1.);
    }
    s.scores = [0, 0];
    s.phase = Phase::Finished;
    assert_eq!(progress(s), 1.);
}

#[test]
fn daylight_eases_live_score_changes_and_tracks_replay_seeks_and_menus() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let mut cycle = Cycle::default();
    g.view.state.phase = Phase::Playing;
    let start = cycle.advance(&g).unwrap();
    g.view.state.tick = HZ / 2;
    g.view.state.scores[0] = 10;
    let moving = cycle.advance(&g).unwrap();
    assert!(moving.position.x > start.position.x);
    assert!(moving.position.x < sample(progress(g.state())).position.x);
    assert!(cycle.advance(&g).is_none());

    g.view.state.phase = Phase::Finished;
    assert_eq!(cycle.advance(&g).unwrap().position, DUSK.position);
    let mut replay = g.view.state.clone();
    replay.phase = Phase::Playing;
    replay.scores = [0, 0];
    replay.tick = replay.duration() / 2;
    g.history.active = Some(replay);
    assert_eq!(cycle.advance(&g).unwrap().position, NOON.position);
    g.history.active.as_mut().unwrap().tick = 0;
    assert_eq!(cycle.advance(&g).unwrap().position, MORNING.position);
    g.room = Room::Home;
    assert_eq!(cycle.advance(&g).unwrap().position, MENU.position);
    assert!(cycle.advance(&g).is_none());
}
