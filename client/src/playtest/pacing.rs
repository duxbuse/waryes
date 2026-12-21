//! Opt-in desktop benchmark. Use real frame intervals and leave the simulation
//! on its normal fixed update schedule. No I/O in the measured interval.
use super::*;
use settings::FrameSummary;

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.launch(Room::Practice);
    g.sim = Some(crossing());
    g.sync();
    g.paused = true;
    g.zoom = g.zoom_for_width(1050.);
    let center = g.map().zones[5].pos;
    g.focus_point(center);
    let duration = std::env::var("ISLE_PACING_SECONDS")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(12)
        .clamp(1, 300);
    let reserves =
        std::env::var_os("ISLE_SUSTAINED").map(|_| Reserves::new(g.sim.as_ref().unwrap()));
    app.insert_resource(Profile {
        reserves,
        fast_pan: std::env::var_os("ISLE_FAST_PAN").is_some(),
        activity: Vec::new(),
        path: folder.join("framepacing.json"),
        duration: duration.into(),
        start: Instant::now(),
        last: Instant::now(),
        stages: [0.; 5],
        frames: vec![],
        elapsed: 0.,
        warmup: 0,
    })
    .add_systems(
        Update,
        (
            begin.before(refresh),
            mark::<0>.after(present_combat).before(fog::draw),
            mark::<1>.after(sight::survey).before(terrain::draw),
            mark::<2>.after(terrain::draw).before(field::animate),
            mark::<3>.after(field::animate).before(settings::diagnose),
            mark::<4>.after(audio::sound),
        ),
    );
}

fn set_pacing_view(g: &mut Game, fraction: f64, fast: bool) {
    g.zoom = g.zoom_for_width(if (0.33..0.66).contains(&fraction) {
        12_000.
    } else {
        1050.
    });
    g.speed = if fast { 8 } else { 1 };
    let mut center = g.map().zones[5].pos;
    if fast {
        let phase = fraction as f32 * std::f32::consts::TAU * 3.;
        center[0] += phase.sin() * 250.;
        center[1] += (2. * phase).sin() * 90.;
    }
    g.focus_point(center);
}

fn crossing() -> State {
    let mut s = State {
        rng: 45,
        ..default()
    };
    s.enable_combat_feedback();
    for seat in 2..10 {
        let deck = (seat / 2) % 4 + 4 * (seat % 2);
        assert!(s.add_guest(seat % 2, catalog().starters[deck].clone()));
    }
    for seat in 0..10 {
        assert!(s.apply(seat, Order::Starter));
        assert!(s.apply(seat, Order::Ready));
    }
    let map = s.map();
    let center = map.zones[5].pos;
    let mut row = [0; 2];
    for u in &mut s.units {
        let n = row[u.team];
        row[u.team] += 1;
        let sign = if u.team == 0 { -1. } else { 1. };
        let p = [
            center[0] + sign * (55. + 13. * (n % 12) as f32),
            center[1] + 22. * ((n / 12) as f32 - 4.),
        ];
        u.pos = map.nearby_ground(p).unwrap_or(center);
        u.mounted = None;
        u.orders.clear();
        u.path.clear();
    }
    s
}

#[derive(Resource)]
struct Profile {
    fast_pan: bool,
    path: PathBuf,
    duration: f64,
    start: Instant,
    last: Instant,
    stages: [f64; 5],
    frames: Vec<[f64; 6]>,
    elapsed: f64,
    warmup: usize,
    reserves: Option<Reserves>,
    activity: Vec<(u32, usize, u32)>,
}

fn mark<const N: usize>(mut p: ResMut<Profile>) {
    let now = Instant::now();
    p.stages[N] = (now - p.last).as_secs_f64();
    p.last = now;
}

fn begin(
    mut p: ResMut<Profile>,
    mut g: ResMut<Game>,
    clock: Res<Time<Real>>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut exit: MessageWriter<AppExit>,
) {
    p.last = Instant::now();
    if g.paused {
        p.warmup += 1;
        if p.warmup >= 30 && p.start.elapsed().as_secs_f32() >= 2.5 {
            set_pacing_view(&mut g, 0., p.fast_pan);
            g.paused = false;
        }
        return;
    }
    if let Some(s) = &mut g.sim {
        let second = s.tick / HZ;
        if second > p.activity.len() as u32 {
            let view = g.state();
            p.activity.push((
                view.tick,
                view.units.len(),
                view.combat.last().map_or(0, |e| e.id),
            ));
        }
    }
    if let (Some(load), Some(s)) = (&mut p.reserves, &mut g.sim) {
        load.feed(s);
    }
    let dt = clock.delta_secs_f64();
    if dt <= 0. {
        return;
    }
    let [refresh, fog, terrain, field, hud] = p.stages;
    p.frames.push([dt, refresh, fog, terrain, field, hud]);
    p.elapsed += dt;
    // Switch once from a tight engagement to sector scale and back.
    let fraction = p.elapsed / p.duration;
    set_pacing_view(&mut g, fraction, p.fast_pan);
    if p.elapsed >= p.duration {
        let mut summary = serde_json::json!({
            "adapter": adapter.map(|a| a.name.clone()),
            "size": g.size.to_array(),
            "vsync": g.settings.vsync,
            "quality": g.settings.quality,
            "speed": g.speed,
            "camera_pan": p.fast_pan,
            "seconds": p.elapsed,
            "ticks": g.state().tick,
            "units_remaining": g.state().units.len(),
            "reserve_units_added": p.reserves.as_ref().map_or(0,|r|r.added),
            "activity_tick_units_last_event": p.activity,
        });
        for (i, name) in [
            "frame",
            "refresh_input",
            "fog_sight",
            "terrain",
            "field",
            "hud",
        ]
        .into_iter()
        .enumerate()
        {
            let mut samples = p.frames.iter().map(|f| f[i]).collect::<Vec<_>>();
            summary[name] = serde_json::to_value(FrameSummary::measure(&mut samples)).unwrap();
        }
        println!("FRAME PACING {}", summary["frame"]);
        summary["samples_seconds"] = serde_json::json!(p.frames);
        fs::write(&p.path, serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
        exit.write(AppExit::Success);
    }
}

#[test]
fn sustained_battle_has_fresh_combat_in_every_ten_second_window() {
    let mut state = crossing();
    let mut reserves = Reserves::new(&state);
    let mut previous = 0;
    for n in 1..=6 {
        for _ in 0..10 * HZ {
            state.step();
            reserves.feed(&mut state);
        }
        let view = state.for_seat(0);
        let event = view.combat.last().map_or(0, |e| e.id);
        eprintln!(
            "{}s {} visible units latest event {event}",
            10 * n,
            view.units.len()
        );
        assert_eq!(state.tick, n * 10 * HZ);
        assert!(view.units.len() >= 90 && event > previous);
        assert!(state.units.windows(2).all(|pair| pair[0].id < pair[1].id));
        previous = event;
    }
}
// Stress fixture only. Feed fresh units into vacated slots every five
// seconds without rewinding the combat reports, camera, score or clock.
struct Reserves {
    slots: Vec<Unit>,
    wave: u32,
    added: usize,
}
impl Reserves {
    fn new(s: &State) -> Self {
        Self {
            slots: s.units.clone(),
            wave: 0,
            added: 0,
        }
    }
    fn feed(&mut self, s: &mut State) {
        let wave = s.tick / (5 * HZ);
        if self.wave == wave || s.phase != Phase::Playing {
            return;
        }
        self.wave = wave;
        for slot in &mut self.slots {
            if s.units.binary_search_by_key(&slot.id, |u| u.id).is_err() {
                slot.id = s.next_id;
                s.next_id += 1;
                slot.born = s.tick;
                s.units.push(slot.clone());
                self.added += 1;
            }
        }
    }
}

#[test]
fn fast_pan_checks_the_highest_manual_speed_with_a_moving_camera() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let center = g.map().zones[5].pos;
    g.focus_point(center);
    let start = g.focus;
    set_pacing_view(&mut g, 0.1, true);
    assert_eq!(g.speed, 8);
    assert!(g.focus.distance(start) > 200. * g.scale());
    set_pacing_view(&mut g, 0.1, false);
    assert_eq!(g.speed, 1);
    assert_eq!(g.focus, start);
}
