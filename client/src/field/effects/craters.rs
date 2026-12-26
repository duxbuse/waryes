//! Index only impacts that this seat observed. The index lives with the
//! round's replay tape, independent of short-lived particles and wreckage.
use super::*;
use isle_rules::{CombatEvent, State};

const TILE: f32 = 200.;
const MAX_RADIUS: f32 = 5.;

struct Crater {
    id: u32,
    pos: Vec2,
    radius: f32,
    landing_tick: u32,
}

#[derive(Default)]
pub(crate) struct Craters {
    tiles: HashMap<IVec2, Vec<Crater>>,
}

fn tile(p: Vec2) -> IVec2 {
    (p / TILE).floor().as_ivec2()
}

impl Craters {
    pub(crate) fn observe(&mut self, state: &State, event: CombatEvent) {
        let Some(hit) = event.impact else { return };
        if let Outcome::Detonation { kind, .. } = hit.outcome {
            // The host already timed and positioned this explosion, even
            // if neither the launch nor a casualty was observed.
            let radius = match kind {
                ShellKind::Howitzer => 4.2,
                ShellKind::Rocket => 2.1,
                _ => 3.,
            };
            self.insert(state, event.id, hit.pos.into(), radius, event.tick);
            return;
        }
        let Some(launch) = event.source else { return };
        if !matches!(hit.outcome, Outcome::Miss | Outcome::Destroyed) {
            return;
        }
        let id = &catalog().units[launch.unit.kind].weapons[launch.slot].id;
        let Some(kind) = audio::family(id) else {
            return;
        };
        let Some(flight) = Flight::heavy(kind, event) else {
            return;
        };
        let hit = flight.landing(hit);
        if hit.unit.is_some_and(|u| u.airborne) {
            return;
        }
        let radius = match kind {
            Sound::Cannon => 1.6,
            Sound::Launcher => 2.1,
            Sound::Missile | Sound::Mortar => 3.,
            Sound::Artillery => 4.2,
            Sound::Bomb => MAX_RADIUS,
            _ => return,
        };
        let seed = shot_seed(event.id);
        let pos = if hit.outcome == Outcome::Miss {
            let axis = impacts::approach(hit, Some(launch), seed);
            impacts::landing(hit, axis, Some(kind), seed, event.tick, launch.unit.id)
        } else {
            Vec2::from(hit.pos)
        };
        let remaining = if launch.stage == isle_rules::ShotStage::Landed {
            flight.travel() - flight.contact_time()
        } else {
            flight.travel()
        };
        let landing_tick = event
            .tick
            .saturating_add((remaining * HZ as f32).ceil() as u32);
        self.insert(state, event.id, pos, radius, landing_tick);
    }

    fn insert(&mut self, state: &State, id: u32, pos: Vec2, radius: f32, landing_tick: u32) {
        let map = state.map();
        if pos.abs().max_element() > map.size / 2.
            || map.shore(pos.to_array()) < 0.
            || map
                .structure_at(pos.to_array())
                .is_some_and(|i| state.buildings.get(i).is_none_or(|&hp| hp > 0.))
        {
            return;
        }
        let bucket = self.tiles.entry(tile(pos)).or_default();
        // Sustained bombardment of one spot doesn't need a stack of
        // identical decals. Preserve earlier, smaller holes for replay.
        if bucket.iter().any(|old| {
            old.landing_tick <= landing_tick
                && old.radius >= radius
                && old.pos.distance_squared(pos) < (radius * 0.45).powi(2)
        }) {
            return;
        }
        bucket.push(Crater {
            id,
            pos,
            radius,
            landing_tick,
        });
    }
}

impl Painter<'_> {
    pub(in crate::field) fn craters(&mut self) {
        let g = self.g;
        let metres = g.metres_per_pixel();
        let tiles = &g.history.craters.tiles;
        if tiles.is_empty() || metres * 0.65 > MAX_RADIUS {
            return;
        }
        let scale = g.scale();
        let bounds = self.visible.inflate(2. * MAX_RADIUS * scale);
        let lo = tile(bounds.min / scale);
        let hi = tile(bounds.max / scale);
        let tick = g.state().tick;
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let Some(bucket) = tiles.get(&IVec2::new(x, y)) else {
                    continue;
                };
                for c in bucket {
                    if c.radius < metres * 0.65 || !bounds.contains(c.pos * scale) {
                        continue;
                    }
                    // Live effects have a presentation clock independent of
                    // simulation speed. After seeking, use the recorded time.
                    let landed = g
                        .feedback
                        .active
                        .iter()
                        .find(|fx| fx.event.id == c.id)
                        .map_or(tick >= c.landing_tick, |fx| fx.impact_age() >= 0.);
                    if landed && !g.map().cleared(c.pos.into()) {
                        self.crater(c.pos.to_array(), c.radius, shot_seed(c.id));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(kind: &str) -> CombatEvent {
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            pos: [-3600., 812.],
            airborne: false,
            kind: catalog().units.iter().position(|u| u.id == kind).unwrap(),
        };
        CombatEvent {
            id: 1,
            tick: HZ,
            source: Some(Launch::new(unit, 0)),
            impact: Some(Impact {
                pos: [-3480., 812.],
                unit: None,
                outcome: Outcome::Miss,
            }),
        }
    }

    #[test]
    fn a_shell_detonation_leaves_one_crater_on_the_reported_tick() {
        let s = State::default();
        let mut marks = Craters::default();
        let mut event = round("sdf_tremor_cannon");
        let hit = event.impact.take().unwrap();
        marks.observe(&s, event);
        assert!(marks.tiles.is_empty());
        event.source = None;
        event.tick += 190;
        event.impact = Some(Impact {
            outcome: Outcome::Detonation {
                kind: ShellKind::Howitzer,
                radius: 40,
            },
            ..hit
        });
        marks.observe(&s, event);
        let holes = &marks.tiles[&tile(hit.pos.into())];
        assert_eq!(holes.len(), 1);
        assert_eq!(holes[0].landing_tick, event.tick);
        assert_eq!(holes[0].pos, Vec2::from(hit.pos));
    }

    #[test]
    fn craters_need_an_observed_heavy_ground_strike() {
        let s = State::default();
        let mut marks = Craters::default();
        let event = round("sdf_tremor_cannon");
        marks.observe(
            &s,
            CombatEvent {
                source: None,
                ..event
            },
        );
        marks.observe(
            &s,
            CombatEvent {
                impact: None,
                ..event
            },
        );
        marks.observe(&s, round("vanguard_hunter_tank_laser"));
        marks.observe(&s, round("sdf_trooper_mech"));
        for outcome in [Outcome::Unaffected, Outcome::Glance, Outcome::Penetration] {
            let mut other = event;
            other.impact.as_mut().unwrap().outcome = outcome;
            marks.observe(&s, other);
        }
        let mut air = event;
        air.impact.as_mut().unwrap().unit = Some(CombatUnit {
            airborne: true,
            ..event.source.unwrap().unit
        });
        marks.observe(&s, air);
        let mut water = event;
        water.impact.as_mut().unwrap().pos = (1..90)
            .map(|i| [i as f32 * 100., 1000.])
            .find(|&p| !s.map().ground(p))
            .unwrap();
        marks.observe(&s, water);
        assert!(marks.tiles.is_empty());
        let cannon = round("sdf_bastion_mbt");
        marks.observe(&s, cannon);
        for i in 2..100 {
            marks.observe(
                &s,
                CombatEvent {
                    id: i,
                    tick: i * HZ,
                    ..event
                },
            );
        }
        let holes = &marks.tiles[&tile(event.impact.unwrap().pos.into())];
        assert_eq!(
            holes.len(),
            2,
            "a larger shell can deepen the same spot once"
        );
        assert!(holes[0].radius < holes[1].radius);
    }

    #[test]
    fn a_missed_missile_leaves_one_crater_at_the_crash_after_the_pass() {
        let s = State::default();
        for (gun, airborne) in [("vanguard_missile_tank", false), ("sdf_cloudguard", true)] {
            let mut event = round(gun);
            let hit = event.impact.as_mut().unwrap();
            hit.unit = Some(CombatUnit {
                id: 2,
                pos: hit.pos,
                airborne,
                ..event.source.unwrap().unit
            });
            let mut marks = Craters::default();
            marks.observe(&s, event);
            let mut feedback = crate::feedback::Feedback::default();
            feedback.playback(&[event], 0., true);
            let fx = &feedback.active[0];
            let hit = fx.visual_impact().unwrap();
            let hole = marks
                .tiles
                .values()
                .flatten()
                .next()
                .expect("crash on land");
            assert_eq!(hole.pos.to_array(), hit.pos);
            assert_eq!(
                hole.landing_tick,
                event.tick + (fx.flight.travel() * HZ as f32).ceil() as u32
            );
            assert!(hole.pos.distance(event.impact.unwrap().pos.into()) > 14.);
            feedback.playback(&[event], 0., false);
            assert_eq!(feedback.active[1].visual_impact(), Some(hit));
            assert!(feedback.new.is_empty());
        }
    }

    #[test]
    fn shell_crater_uses_the_same_offset_as_the_rendered_ground_burst() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let mut e = round("sdf_tremor_cannon");
        let mut hit = e.impact.unwrap();
        let launch = e.source.unwrap();
        hit.unit = Some(CombatUnit {
            pos: hit.pos,
            id: 2,
            owner: 1,
            ..launch.unit
        });
        e.impact = Some(hit);
        let mut marks = Craters::default();
        marks.observe(g.state(), e);
        let hole = marks.tiles.values().flatten().next().unwrap();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let painter = Painter::begin(&g, &mut mesh);
        let seed = shot_seed(e.id);
        let shot = Shot {
            launch,
            tick: e.tick,
            kind: Sound::Artillery,
            flight: Flight::Shell {
                kind: isle_rules::ShellKind::Howitzer,
                seconds: 0.5,
            },
            age: 0.5,
            seed,
        };
        let strike = Strike::new(&painter, hit, Some(&shot), seed);
        assert!(((strike.pos - painter.eye * 1.02).xz() / g.scale()).abs_diff_eq(hole.pos, 0.001));
        assert!(hole.pos.distance(hit.pos.into()) > 6.);
    }
}
