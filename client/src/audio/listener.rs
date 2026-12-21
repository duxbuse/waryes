//! Measure travel from successive authorised snapshots, never from orders,
//! unsmoothed camera movement, or a predicted destination.
use super::*;

#[derive(Default)]
pub(super) struct Listener {
    tick: Option<u32>,
    elapsed: u32,
    view: View,
    previous: HashMap<u32, Vec2>,
    current: HashMap<u32, Vec2>,
    scene: mix::Scene,
}

fn place(levels: &mut [f32; 2], pan: f32, gain: f32) {
    let p = pan.clamp(-0.9, 0.9);
    for (level, power) in levels.iter_mut().zip([1. - p, 1. + p]) {
        // A convoy fills out the stereo image without adding the loudness
        // of every individual engine.
        *level = level.max(gain * (power * 0.5).sqrt());
    }
}

impl Listener {
    pub fn reset(&mut self) {
        self.current.clear();
        self.previous.clear();
        self.tick = None;
        self.elapsed = 0;
        self.view = View::default();
        self.scene = mix::Scene::default();
    }

    pub fn hear(&mut self, g: &Game, view: View) -> mix::Scene {
        if g.paused || g.options || g.confirm || g.guide.is_some() {
            self.reset();
            return self.scene;
        }
        let state = g.state();
        let wind = 1. / (1. + g.metres_per_pixel() * g.field_rect().width() / 8200.);
        // Camera updates can arrive between snapshots. Reuse the same
        // motion samples, but apply the new distance and stereo position.
        if self.tick != Some(state.tick) {
            self.elapsed = self.tick.map_or(0, |t| state.tick.saturating_sub(t));
            self.tick = Some(state.tick);
            std::mem::swap(&mut self.previous, &mut self.current);
            self.current.clear();
        } else if self.view == view {
            self.scene.wind = wind;
            return self.scene;
        }
        self.view = view;
        self.scene = mix::Scene { wind, ..default() };
        if !view.audible() || g.settings.effects == 0 {
            return self.scene;
        }
        let elapsed = self.elapsed;
        let mut nearest = 0.;
        for unit in state
            .units
            .iter()
            .filter(|u| u.present() && u.building.is_none())
        {
            let Some((offset, distance, volume)) = view.local(unit.pos) else {
                continue;
            };
            let kind = &catalog().units[unit.kind];
            let pos = Vec2::from(unit.pos);
            let pan = offset.x;
            let gain = |radius: f32| {
                volume / (1. + (distance / radius).powi(2) + (view.width() / (4. * radius)).powi(2))
            };
            if unit.airborne() {
                if unit.plane() {
                    place(&mut self.scene.jet, pan, gain(1030.));
                } else {
                    place(&mut self.scene.rotor, pan, gain(660.));
                }
            } else if !unit.can_fly() && !kind.can_be_transported && kind.speed > 5. {
                self.current.insert(unit.id, pos);
                if !(1..=HZ / 2).contains(&elapsed) {
                    continue;
                }
                let Some(&old) = self.previous.get(&unit.id) else {
                    continue;
                };
                let speed = pos.distance(old) * HZ as f32 / elapsed as f32;
                if speed < 0.5 {
                    continue;
                }
                let load = (speed / kind.road_mps().max(kind.field_mps())).min(1.);
                let level = gain(395.) * (0.44 + 0.56 * load);
                if level > nearest {
                    nearest = level;
                    self.scene.revs = load;
                }
                place(&mut self.scene.ground, pan, level);
            }
        }
        self.scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> Game {
        let mut g = Game {
            room: Room::Practice,
            ..default()
        };
        g.view.connected = true;
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(800.);
        g.focus_point([0., 0.]);
        g
    }

    fn unit(id: u32, name: &str, x: f32) -> Unit {
        Unit {
            id,
            hp: 10.,
            kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
            pos: [x, 0.],
            ..default()
        }
    }

    #[test]
    fn engine_load_uses_distance_per_tick_and_kilometres_per_hour() {
        let mut g = field();
        let mut listener = Listener::default();
        g.view.state.units = vec![unit(1, "sdf_transport_truck", 0.)];
        listener.hear(&g, View::new(&g));
        // At 60 km/h a 120 km/h truck covers 8 1/3 metres in half a second.
        g.view.state.tick += HZ / 2;
        g.view.state.units[0].pos[0] = 60. / 3.6 * (HZ / 2) as f32 / HZ as f32;
        let moving = listener.hear(&g, View::new(&g));
        assert!((moving.revs - 0.5).abs() < 0.001, "{}", moving.revs);
    }

    #[test]
    fn only_visible_travel_and_airborne_engines_make_sound() {
        let mut g = field();
        let mut listener = Listener::default();
        let tank = unit(1, "sdf_bastion_mbt", -150.);
        let mut passengers = unit(2, "sdf_trooper", 140.);
        passengers.mounted = Some(1);
        let mut wreck = unit(3, "sdf_falcon_gunship_at", 70.);
        wreck.hp = 0.;
        g.view.state.units = vec![tank.clone(), passengers, wreck];
        let first = listener.hear(&g, View::new(&g));
        assert_eq!(first.ground, [0.; 2]);
        assert_eq!(first.rotor, [0.; 2]);
        g.view.state.tick += 6;
        g.view.state.units[0].pos[0] += 5.;
        let moving = listener.hear(&g, View::new(&g));
        assert!(moving.ground[0] > moving.ground[1] && moving.revs > 0.3);
        assert_eq!(listener.hear(&g, View::new(&g)), moving);
        g.view.state.tick += 6;
        assert_eq!(listener.hear(&g, View::new(&g)).ground, [0.; 2]);
        g.view.state.tick += 6;
        g.view.state.units = vec![
            unit(4, "sdf_falcon_gunship_at", 195.),
            unit(5, "sdf_nova_fighter_strike", -105.),
        ];
        let air = listener.hear(&g, View::new(&g));
        assert!(air.rotor[1] > air.rotor[0] && air.jet[0] > air.jet[1]);
        g.view.state.tick += 6;
        g.view.state.units = vec![tank];
        let regained = listener.hear(&g, View::new(&g));
        assert_eq!(regained, first);
        g.view.state.tick += 6;
        g.zoom = 1.;
        g.view
            .state
            .units
            .push(unit(5, "sdf_nova_fighter_strike", -105.));
        let map = listener.hear(&g, View::new(&g));
        assert!(map.wind < first.wind);
        assert_eq!(map.jet, [0.; 2]);
    }

    #[test]
    fn menu_pause_replay_mute_disconnect_and_round_change_drop_the_scene() {
        let mut g = field();
        let mut output = Output::default();
        let scene = |out: &mut Output, g: &Game| {
            out.update(g);
            mix::Scene::unpack(out.atmosphere.load(Ordering::Acquire))
        };
        g.view.state.units = vec![unit(1, "sdf_bastion_mbt", 0.)];
        assert!(scene(&mut output, &g).wind > 0.);
        g.view.state.tick += 3;
        g.view.state.units[0].pos[0] = 2.;
        assert!(scene(&mut output, &g).revs > 0.);
        g.view.state.round += 1;
        assert_eq!(scene(&mut output, &g).revs, 0.);
        for (room, paused, replay, connected, volume) in [
            (Room::Home, false, None, true, 100),
            (Room::Practice, true, None, true, 100),
            (Room::Practice, false, Some(0), true, 100),
            (Room::Practice, false, None, false, 100),
            (Room::Practice, false, None, true, 0),
        ] {
            g.room = room;
            g.paused = paused;
            g.history.cursor = replay;
            g.view.connected = connected;
            g.settings.master = volume;
            assert_eq!(scene(&mut output, &g), mix::Scene::default());
        }
    }

    #[test]
    fn overview_silences_even_selected_units_at_the_centre() {
        let mut g = field();
        g.zoom = 1.;
        g.focus_point([0., 0.]);
        assert!(spatial(&g, View::new(&g), Sound::Cannon, [0., 0.], 1, true).is_none());
    }

    #[test]
    fn heavy_blasts_obey_the_same_camera_limits_as_rifles() {
        let g = field();
        let view = View::new(&g);
        for sound in [Sound::Cannon, Sound::Explosion, Sound::Rifle, Sound::Hit] {
            let close = spatial(&g, view, sound, [200., 0.], 1, false).unwrap();
            let edge = spatial(&g, view, sound, [350., 0.], 1, false).unwrap();
            assert!(edge.gain < close.gain && edge.pan > close.pan);
            assert!(edge.distant > close.distant && edge.priority < close.priority);
            assert!(spatial(&g, view, sound, [2000., 0.], 1, true).is_none());
        }
    }
    #[test]
    fn camera_motion_between_snapshots_repositions_the_same_engines() {
        let mut g = field();
        let mut l = Listener::default();
        g.view.state.units = vec![
            unit(1, "sdf_transport_truck", 0.),
            unit(2, "sdf_falcon_gunship_at", 100.),
            unit(3, "sdf_nova_fighter_strike", -100.),
        ];
        l.hear(&g, View::new(&g));
        g.view.state.tick += 6;
        g.view.state.units[0].pos[0] = 2.;
        let close = l.hear(&g, View::new(&g));
        for levels in [close.ground, close.jet, close.rotor] {
            assert!(levels[0] > 0. && levels[1] > 0.);
        }
        for (width, x) in [(800., 5000.), (3000., 0.), (2500., 1150.)] {
            g.zoom = g.zoom_for_width(width);
            g.focus_point([x, 0.]);
            let far = l.hear(&g, View::new(&g));
            assert!(far.wind > 0.);
            assert_eq!(
                far,
                mix::Scene {
                    wind: far.wind,
                    ..default()
                }
            );
            g.zoom = g.zoom_for_width(800.);
            g.focus_point([0., 0.]);
            assert_eq!(l.hear(&g, View::new(&g)), close);
        }
    }

    #[test]
    fn camera_zoom_fades_combat_and_world_distance_is_an_independent_limit() {
        let mut g = field();
        let mut previous = f32::INFINITY;
        for width in [800., 1500., 2000., 2500., 3000.] {
            g.zoom = g.zoom_for_width(width);
            let view = View::new(&g);
            let gain = spatial(&g, view, Sound::Cannon, [0., 0.], 1, false).map_or(0., |c| c.gain);
            assert!(gain < previous);
            previous = gain;
            // Inside the frame at 2.5 km wide, but outside hearing distance.
            assert!(spatial(&g, view, Sound::Explosion, [1100., 0.], 2, true).is_none());
            println!("field width {width} m, centre gain {gain:.3}");
        }
        assert_eq!(previous, 0.);
    }

    #[test]
    fn zooming_out_drops_active_and_queued_gunfire_without_muting_alerts() {
        let mut g = field();
        let close = View::new(&g);
        let shot = spatial(&g, close, Sound::Cannon, [0., 0.], 1, false).unwrap();
        let mut mix = Mix::default();
        let mut block = [[0; 2]; RATE / 100];
        mix.follow(close);
        mix.start(shot);
        mix.render(&mut block, [100, 0, 100]);
        assert!(block.iter().flatten().any(|&x| x != 0));
        g.zoom = 1.;
        let overview = View::new(&g);
        mix.follow(overview);
        mix.start(shot); // queued against the old view
        mix.render(&mut block, [100, 0, 100]);
        mix.render_with_music(&mut block, [100, 0, 100], |gain| {
            assert_eq!(gain, 1.);
            [0.; 2]
        });
        assert!(block.iter().flatten().all(|&x| x == 0));
        mix.start(spatial(&g, overview, Sound::Loss, [20_000., 0.], 2, true).unwrap());
        mix.follow(close);
        mix.render(&mut block, [100, 0, 100]);
        assert!(block.iter().flatten().any(|&x| x != 0));
    }

    #[cfg(feature = "playtest")]
    #[test]
    fn pan_away_from_aircraft_fades_the_rendered_engines_in_one_frame() {
        let mut g = field();
        g.settings.ambience = 0;
        g.view.state.units = vec![
            unit(1, "sdf_falcon_gunship_at", 0.),
            unit(2, "sdf_nova_fighter_strike", 0.),
        ];
        let mut mixer = OfflineMixer::default();
        let peak = |m: &mut OfflineMixer, game: &Game| {
            m.frame(game)
                .into_iter()
                .flatten()
                .map(i16::unsigned_abs)
                .max()
                .unwrap()
        };
        let nearby = peak(&mut mixer, &g);
        assert!(nearby > 0);
        g.focus_point([12000., 0.]);
        let transition = peak(&mut mixer, &g);
        let distant = peak(&mut mixer, &g);
        println!(
            "aircraft peak samples: nearby {nearby}, transition {transition}, after 33 ms {distant}"
        );
        assert_eq!(distant, 0);
    }
}
