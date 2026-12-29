//! Falling aircraft keep their momentum and damage the ground on contact.
use super::*;

/// An observed loss. Both the host and the renderer sample this trajectory
/// from the kill tick, even if a later snapshot skips the actual touchdown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AircraftFall {
    pub id: u32,
    pub start: u32,
    pub landing: u32,
    pub origin: Point,
    /// Actual motion in metres per second, independent of the nose heading.
    pub velocity: Point,
    pub height: f32,
}

impl AircraftFall {
    pub const RADIUS: u16 = 24;
    const DOWN: f32 = 21.2;

    pub fn new(id: u32, start: u32, origin: Point, velocity: Point, height: f32) -> Self {
        let seconds = ((Self::DOWN * Self::DOWN + 19.62 * height).sqrt() - Self::DOWN) / 9.81;
        let ticks = ((seconds * HZ as f32).ceil() as u32).max(1);
        Self {
            id,
            start,
            landing: start.saturating_add(ticks),
            origin,
            velocity,
            height,
        }
    }

    pub fn duration(self) -> f32 {
        self.landing.saturating_sub(self.start) as f32 / HZ as f32
    }

    pub fn position(self, age: f32) -> Point {
        let t = age.clamp(0., self.duration());
        // Carry the last movement vector into a slowing, tumbling descent.
        let travel = t / (1. + 0.12 * t);
        [0, 1].map(|i| self.origin[i] + self.velocity[i] * travel)
    }

    pub fn altitude(self, age: f32) -> f32 {
        let t = age.clamp(0., self.duration());
        (self.height - t * (Self::DOWN + 4.905 * t)).max(0.)
    }

    pub fn touchdown(self) -> Point {
        self.position(self.duration())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingCrash {
    pub(in crate::battle) fall: AircraftFall,
    source: u32,
    team: usize,
}

impl PendingCrash {
    pub(super) fn new(unit: &Unit, tick: u32, source: u32, team: usize) -> Self {
        let mut velocity = unit.last_step.map(|delta| delta * HZ as f32);
        // A newly arrived jet may be hit before its first movement sample.
        // Helicopters, on the other hand, can truly be stationary in hover.
        if unit.plane() && velocity == [0.; 2] {
            velocity = (glam::Vec2::from_angle(unit.heading) * unit.data().road_mps()).into();
        }
        let height = if unit.plane() {
            64.
        } else {
            42. * (1. - unit.landing_ticks as f32 / LANDING_TICKS as f32)
        };
        Self {
            fall: AircraftFall::new(unit.id, tick, unit.pos, velocity, height),
            source,
            team,
        }
    }
}

impl State {
    pub(in crate::battle) fn land_crashes(&mut self) {
        if self.pending_crashes.is_empty() {
            return;
        }
        let mut pending = std::mem::take(&mut self.pending_crashes);
        pending.retain(|crash| {
            if self.tick < crash.fall.landing {
                return true;
            }
            let centre = crash.fall.touchdown();
            // Keep flying across an open map edge. Do not snap a departing
            // aircraft back to the border and damage units there.
            if centre.iter().all(|v| v.abs() <= self.map().size * 0.5) {
                self.crash_blast(*crash, centre);
            }
            false
        });
        self.pending_crashes = pending;
    }

    fn crash_blast(&mut self, crash: PendingCrash, centre: Point) {
        let radius = AircraftFall::RADIUS;
        let ground =
            [0, 1].map(|team| self.combat_history.is_some() && self.observes_ground(team, centre));
        // A witness can follow the wreck even across a sight boundary.
        // The ground casualties still require independent observations.
        let seen = [0, 1].map(|team| {
            ground[team]
                || self
                    .combat_history
                    .as_ref()
                    .is_some_and(|h| h[team].falls.contains(&crash.fall))
        });
        self.report_impact(
            seen,
            Impact {
                pos: centre,
                unit: None,
                outcome: Outcome::Crash { radius },
            },
        );
        for (mark, falloff, visible) in self.blast_targets(centre, f32::from(radius), ground) {
            let pos = mark.pos(self);
            let damage = 12. * falloff;
            let (unit, outcome) = match mark {
                Mark::Unit(j) => {
                    let u = &self.units[j];
                    if u.spawn_protected(self.tick) || u.close.flight_ticks > 0 {
                        continue;
                    }
                    let contact = CombatUnit::from(u);
                    let protection = match u.building.and_then(|b| self.building(b)) {
                        Some(site) if !site.defensive => Unit::GARRISON_DAMAGE_FRACTION,
                        Some(site) if site.heavy => 0.25,
                        Some(_) => 0.5,
                        None => 1. - u.cover_from(self, centre).min(0.8),
                    };
                    // The blow comes down through the roof. There is no
                    // accuracy roll, second weapon fire or aim retaliation.
                    let loss = damage * protection * 100. / (100. + u.data().armor[3]);
                    let u = &mut self.units[j];
                    u.hp = (u.hp - loss).max(0.);
                    u.morale = (u.morale - 2. * loss).max(0.);
                    let killed = self.finish_damage(j, crash.source, crash.team);
                    (
                        Some(contact),
                        if killed {
                            Outcome::Destroyed
                        } else {
                            Outcome::Penetration
                        },
                    )
                }
                Mark::Structure(b) => (None, self.apply_structure_damage(b, true, damage, centre)),
                Mark::Ground(_) | Mark::Wreck(_) => {
                    unreachable!("a crash affects only units and sites")
                }
            };
            self.report_impact(visible, Impact { pos, unit, outcome });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: u32, name: &str, pos: Point) -> Unit {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let data = &catalog().units[kind];
        Unit {
            id,
            kind,
            pos,
            team: 1,
            owner: 1,
            hp: data.hp,
            morale: 100.,
            ammo: vec![0; data.weapons.len()],
            timers: vec![0.; data.weapons.len()],
            ..Default::default()
        }
    }

    #[test]
    fn a_shot_down_hovering_helicopter_damages_ground_only_on_contact() {
        let mut s = State {
            phase: Phase::Playing,
            tick: 300 * HZ,
            ..Default::default()
        };
        let p = [-3460., 812.];
        s.units.push(unit(1, "vanguard_raven_hunter", p));
        s.units.push(unit(2, "vanguard_hunter_tank", p));
        s.units[0].hp = 0.;
        assert!(s.finish_damage(0, 3, 0));
        let hp = s.units[1].hp;
        for _ in 0..88 {
            s.step();
        }
        assert_eq!(s.units.len(), 1);
        assert_eq!(s.units[0].hp, hp);
        s.step();
        let damaged = s.units[0].hp;
        assert!(damaged < hp, "no impact damage");
        s.step();
        assert_eq!(s.units[0].hp, damaged, "duplicate crash");
    }

    #[test]
    fn a_live_aa_kill_carries_velocity_and_shares_no_hidden_casualties() {
        let mut s = State {
            phase: Phase::Playing,
            tick: 300 * HZ,
            rng: 1,
            next_id: 4,
            ..Default::default()
        };
        s.enable_combat_feedback();
        let mut gun = unit(1, "sdf_cloudguard", [-3565., 812.]);
        gun.team = 0;
        gun.owner = 0;
        gun.orders.push(Action::Attack(2));
        gun.ammo[0] = 1;
        let mut raven = unit(2, "vanguard_raven_hunter", [-3460., 812.]);
        // The helicopter is already cruising when the AA gun acquires it.
        raven.drive_speed = raven.data().road_mps();
        raven.auto_evade_disabled = true;
        raven.hp = 1.;
        raven.orders.push(Action::Move([-60., 812.]));
        raven.path.push([-60., 812.]);
        s.units = vec![gun, raven];
        for _ in 0..6 * HZ {
            s.step();
            if !s.pending_crashes.is_empty() {
                break;
            }
        }
        let view = s.for_seat(0);
        assert!(view.pending_crashes.is_empty());
        assert_eq!(view.falls.len(), 1);
        assert_eq!(view.falls, s.for_seat(1).falls);
        let f = view.falls[0];
        assert_eq!((f.start, f.id, f.landing), (s.tick, 2, s.tick + 89));
        assert!(view.combat.iter().any(|e| {
            e.tick == f.start
                && e.impact
                    .is_some_and(|h| h.outcome == Outcome::Destroyed && h.pos == f.origin)
        }));
        assert!(f.velocity[0] > 96. && f.velocity[1] == 0.);
        assert!((122.0..123.0).contains(&(f.touchdown()[0] - f.origin[0])));
        assert!(f.altitude(f.duration() - STEP) > 0.);
        assert_eq!(f.altitude(f.duration()), 0.);

        // No surviving observer for side zero. A tank arrives just before
        // impact, unknown to the team which saw the airframe go down.
        s.units.clear();
        while s.tick + 1 < f.landing {
            s.step();
        }
        assert!(s.for_seat(0).combat.is_empty());
        assert_eq!(s.for_seat(0).falls, [f]);
        let tank = unit(3, "vanguard_hunter_tank", f.touchdown());
        let hp = tank.hp;
        s.units.push(tank);
        let mut headless = s.clone();
        headless.combat_history = None;
        headless.step();
        s.step();
        assert_eq!(headless.units, s.units);
        assert_eq!(headless.rng, s.rng);
        assert!(s.units[0].hp < hp);
        let ground = s.for_seat(0);
        assert_eq!(ground.combat.len(), 1);
        let report = ground.combat[0];
        assert_eq!(report.tick, f.landing);
        assert!(report.source.is_none());
        let impact = report.impact.unwrap();
        assert_eq!(impact.pos, f.touchdown());
        assert!(impact.unit.is_none());
        assert_eq!(
            impact.outcome,
            Outcome::Crash {
                radius: AircraftFall::RADIUS
            }
        );
        assert!(
            s.for_seat(1)
                .combat
                .iter()
                .any(|e| e.impact.and_then(|i| i.unit).is_some_and(|u| u.id == 3))
        );
        for _ in 0..COMBAT_WINDOW {
            s.step();
        }
        assert!(s.for_seat(0).falls.is_empty());
        assert!(s.for_seat(0).combat.is_empty());
    }

    #[test]
    fn an_unseen_loss_does_not_reveal_a_track_or_flash() {
        let mut s = State::default();
        s.enable_combat_feedback();
        let p = [-3460., 812.];
        s.units.push(unit(1, "vanguard_raven_hunter", p));
        let reports = s
            .observe_impacts(Some(&s.units[0]), p)
            .map(|impact| CombatEvent {
                id: 0,
                tick: s.tick,
                source: None,
                impact,
            });
        s.units[0].hp = 0.;
        s.finish_damage(0, 2, 0);
        s.record_discharge(reports, Outcome::Destroyed);
        assert!(s.for_seat(0).falls.is_empty());
        assert_eq!(s.for_seat(1).falls.len(), 1);
        s.tick = s.pending_crashes[0].fall.landing;
        s.land_crashes();
        assert!(s.for_seat(0).combat.is_empty());
    }

    #[test]
    fn a_jet_keeps_its_last_vector_while_landed_and_departed_craft_cause_no_blast() {
        let mut s = State::default();
        let edge = s.map().size * 0.5;
        let p = [edge - 5., 0.];
        let mut jet = unit(1, "sdf_nova_aa", p);
        jet.last_step = [3., -2.];
        jet.hp = 0.;
        let mut landed = unit(2, "vanguard_command_lift", p);
        landed.landing_ticks = LANDING_TICKS;
        landed.hp = 0.;
        let tank = unit(3, "vanguard_hunter_tank", p);
        let hp = tank.hp;
        s.units = vec![jet, landed, tank];
        s.finish_damage(0, 4, 0);
        s.finish_damage(1, 4, 0);
        assert_eq!(s.pending_crashes.len(), 1);
        let f = s.pending_crashes[0].fall;
        assert_eq!(f.velocity, [180., -120.]);
        assert_eq!(f.landing - f.start, 123);
        assert!(f.touchdown()[0] > edge);
        s.tick = f.landing;
        s.land_crashes();
        assert!(s.pending_crashes.is_empty());
        assert_eq!(s.units[2].hp, hp);
    }

    #[test]
    fn ground_impact_has_falloff_hits_both_teams_and_spares_airborne_units() {
        let mut s = State::default();
        let p = [-3460., 812.];
        let mut helo = unit(1, "vanguard_raven_hunter", p);
        helo.hp = 0.;
        let mut near = unit(2, "vanguard_hunter_tank", p);
        near.team = 0;
        near.owner = 0;
        let hp = near.hp;
        s.units = vec![
            helo,
            near,
            unit(3, "vanguard_hunter_tank", [p[0] + 12., p[1]]),
            unit(4, "vanguard_hunter_tank", [p[0] + 24., p[1]]),
            unit(5, "vanguard_raven_hunter", p),
            unit(6, "vanguard_hunter_tank", p),
        ];
        s.units[5].born = 80;
        s.finish_damage(0, 7, 0);
        s.tick = s.pending_crashes[0].fall.landing;
        s.land_crashes();
        assert!(s.units[1].hp < s.units[2].hp);
        assert!(s.units[2].hp < hp);
        assert_eq!(s.units[3].hp, hp);
        assert_eq!(s.units[4].hp, s.units[4].data().hp);
        assert_eq!(s.units[5].hp, hp);
    }

    #[test]
    fn a_crash_damages_each_roof_once_and_protects_its_garrison() {
        let mut s = State::default();
        let mut site = s.building(0).unwrap();
        let mut helo = unit(1, "vanguard_raven_hunter", site.pos);
        helo.hp = 0.;
        let mut occupant = unit(2, "vanguard_hunter_tank", site.pos);
        occupant.building = Some(0);
        let hp = occupant.hp;
        s.units = vec![helo, occupant];
        s.finish_damage(0, 3, 0);
        s.tick = s.pending_crashes[0].fall.landing;
        s.land_crashes();
        site.hp -= 12.;
        assert_eq!(s.buildings[0], site.hp);
        assert!(s.units[1].hp < hp && s.units[1].hp >= hp - 2.4);
    }
}
