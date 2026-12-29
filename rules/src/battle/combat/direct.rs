//! Direct shots spend ammunition at launch. Keep stable unit IDs, never
//! vector indices, across the movement and casualty passes between ticks.
use super::*;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    Unit(u32),
    Structure(usize),
    Ground(Point),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingShot {
    gun: Gun,
    source: Launch,
    aim: Aim,
    intercept: Point,
    airborne_target: bool,
    guidance: Option<Guidance>,
    range: f32,
    observed: bool,
    pub(in crate::battle) landing: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Guidance {
    launched: u32,
    tracking: Tracking,
    step: f32,
    reports: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tracking {
    LineOfSight,
    Lost,
    Homing {
        warning: movement::MissileWarning,
        decoy: Option<Point>,
    },
}

impl Unit {
    /// React to the most imminent hostile missile. Even after losing
    /// guidance it is still in flight and can hit its original target.
    pub(in crate::battle) fn missile_warning(
        &self,
        shots: &[PendingShot],
        tick: u32,
    ) -> Option<movement::Evasion> {
        if shots.is_empty() {
            return None;
        }
        let rank = self.veterancy.min(catalog::MAX_VETERANCY);
        let air = self.airborne();
        let delay = if air && !self.auto_evade_disabled {
            (3 - rank) * HZ / 10
        } else if self.has_launcher() && !self.auto_smoke_disabled {
            (4 - rank) * HZ / 20
        } else {
            return None;
        };
        shots
            .iter()
            .filter_map(|shot| {
                let seeker = shot.guidance?;
                let warning = match seeker.tracking {
                    Tracking::Homing { warning, .. } if air => movement::Evasion::Air(warning),
                    Tracking::LineOfSight | Tracking::Lost if !air => {
                        movement::Evasion::ReverseFrom(shot.gun.origin)
                    }
                    _ => return None,
                };
                (shot.aim == Aim::Unit(self.id)
                    && shot.gun.team != self.team
                    && tick >= seeker.launched + delay
                    && tick <= shot.landing)
                    .then_some((shot.landing, warning))
            })
            .min_by_key(|&(landing, _)| landing)
            .map(|(_, warning)| warning)
    }

    fn predicted_position(&self, ticks: u32, edge: f32) -> Point {
        let lead = Vec2::from(self.last_step) * ticks as f32;
        (Vec2::from(self.pos) + lead)
            .clamp(Vec2::splat(-edge), Vec2::splat(edge))
            .into()
    }

    fn contact_radius(&self) -> f32 {
        if self.plane() {
            12.
        } else if self.airborne() {
            6.
        } else {
            movement::hull_radius(self)
        }
    }
}

impl State {
    pub(in crate::battle) fn deploy_flares(&mut self, i: usize, launched_through: u32) {
        let u = &self.units[i];
        let burst = FlareBurst {
            tick: self.tick,
            origin: u.pos,
            heading: u.heading,
            kind: u.kind,
        };
        if self.combat_history.is_some() {
            let seen = self.visible(u);
            if let Some(history) = &mut self.combat_history {
                for (team, stream) in Arc::make_mut(history).iter_mut().enumerate() {
                    if (u.team == team || seen) && stream.flares.len() < MAX_COMBAT_EVENTS {
                        stream.flares.push(burst);
                    }
                }
            }
        }
        let edge = self.map().size * 0.5;
        // Roll once per incoming missile at release. Later launches get no
        // roll, even while the previous flares are still burning.
        for shot in &mut self.pending_shots {
            if shot.aim == Aim::Unit(u.id)
                && shot.gun.team != u.team
                && let Some(seeker) = &mut shot.guidance
                && let Tracking::Homing { decoy, .. } = &mut seeker.tracking
                && seeker.launched <= launched_through
                && shot.landing >= self.tick
            {
                let roll = draw(&mut self.rng);
                if roll < FlareBurst::DECOY_CHANCE {
                    let side = if roll < FlareBurst::DECOY_CHANCE * 0.5 {
                        -1.
                    } else {
                        1.
                    };
                    let age = (shot.landing - self.tick) as f32 * STEP;
                    *decoy = Some(burst.position(age, side).map(|v| v.clamp(-edge, edge)));
                }
            }
        }
        self.units[i].flares_spent = true;
        self.units[i].smoke_service = 0;
    }

    pub(in crate::battle) fn visible_guidance(
        &self,
        team: usize,
        visible: &[u32],
    ) -> Vec<(u32, Point)> {
        self.pending_shots
            .iter()
            .filter_map(|shot| {
                let Aim::Unit(id) = shot.aim else { return None };
                let report = shot.guidance?.reports[team];
                (report != 0 && visible.binary_search(&id).is_ok())
                    .then_some((report, shot.intercept))
            })
            .take(MAX_COMBAT_EVENTS)
            .collect()
    }

    pub(super) fn fire_direct(
        &mut self,
        i: usize,
        slot: usize,
        mark: Mark,
        moving: bool,
    ) -> Outcome {
        let shooter = &self.units[i];
        let gun = Gun::at_launch(shooter, moving);
        let weapon = &shooter.data().weapons[slot];
        let pos = mark.pos(self);
        let range = distance(gun.origin, pos);
        let ticks = Projectile::direct(&weapon.id).ticks(range);
        let target = match mark {
            Mark::Unit(j) => Some(&self.units[j]),
            _ => None,
        };
        let mut shot = PendingShot {
            gun,
            source: Launch::new(shooter.into(), slot),
            aim: match mark {
                Mark::Unit(j) => Aim::Unit(self.units[j].id),
                Mark::Structure(b) => Aim::Structure(b),
                Mark::Ground(_) | Mark::Wreck(_) => Aim::Ground(pos),
            },
            range,
            airborne_target: target.is_some_and(Unit::airborne),
            intercept: target.map_or(pos, |t| t.predicted_position(ticks, self.map().size * 0.5)),
            guidance: target.filter(|_| weapon.guided).map(|t| Guidance {
                launched: self.tick,
                tracking: match movement::MissileWarning::at_launch(
                    t,
                    gun.origin,
                    self.map().size,
                    ticks,
                ) {
                    Some(warning) => Tracking::Homing {
                        warning,
                        decoy: None,
                    },
                    None => Tracking::LineOfSight,
                },
                // Maximum movement of the predicted intercept in metres per
                // tick. An AA seeker can follow a bank but lose a hard break.
                step: STEP
                    * if t.plane() {
                        120.
                    } else if t.airborne() {
                        36.
                    } else {
                        14.
                    },
                reports: [0; 2],
            }),
            observed: self.combat_history.is_some() && self.visible(shooter),
            landing: self.tick + ticks,
        };
        if ticks == 0 {
            return self.land_shot(shot, ShotStage::Instant);
        }
        if self.combat_history.is_some() {
            let aims = self.observe_impacts(target, pos);
            let reports = [0, 1].map(|team| {
                let mut source = shot.source;
                if let Some(aim) = aims[team] {
                    source.stage = ShotStage::Flying {
                        aim: shot.intercept,
                        target: aim.unit,
                        landing: shot.landing,
                    };
                }
                CombatEvent {
                    id: 0,
                    tick: self.tick,
                    source: (team == gun.team || shot.observed).then_some(source),
                    impact: None,
                }
            });
            let ids = self.record_discharge(reports, Outcome::Unaffected);
            if let Some(guidance) = &mut shot.guidance {
                guidance.reports =
                    [0, 1].map(|team| if aims[team].is_some() { ids[team] } else { 0 });
            }
        }
        // Return-fire orders can answer the discharge while its round travels.
        if let Mark::Unit(j) = mark {
            let target = &mut self.units[j];
            if target.return_fire && target.team != gun.team {
                target.retaliate = Some(gun.id);
            }
        }
        self.pending_shots.push(shot);
        Outcome::Unaffected
    }

    pub(in crate::battle) fn land_shots(&mut self) {
        if self.pending_shots.is_empty() {
            return;
        }
        let mut shots = std::mem::take(&mut self.pending_shots);
        shots.retain_mut(|shot| {
            if let Some(seeker) = &mut shot.guidance
                && self.tick > seeker.launched
                && let Aim::Unit(id) = shot.aim
                && let Some(j) = self.index(id).filter(|&j| self.units[j].present())
            {
                let remaining = shot.landing.saturating_sub(self.tick);
                let current = Vec2::from(shot.intercept);
                let target = &self.units[j];
                let edge = self.map().size * 0.5;
                shot.intercept = match seeker.tracking {
                    Tracking::Homing {
                        decoy: Some(decoy), ..
                    } => current.lerp(decoy.into(), 1. / (remaining + 1) as f32),
                    Tracking::Lost => current,
                    Tracking::LineOfSight
                        if !self.index(shot.gun.id).is_some_and(|i| {
                            let launcher = &self.units[i];
                            launcher.present() && self.direct_sight(launcher, target)
                        }) =>
                    {
                        // Lose the link permanently. Scatter once across the
                        // last solution, never around the hidden target.
                        seeker.tracking = Tracking::Lost;
                        let lateral = (current - Vec2::from(shot.gun.origin))
                            .normalize_or_zero()
                            .perp();
                        let drift = (draw(&mut self.rng) - 0.5) * 50.;
                        (current + lateral * drift).clamp(Vec2::splat(-edge), Vec2::splat(edge))
                    }
                    _ => {
                        let goal = target.predicted_position(remaining, edge);
                        current.move_towards(goal.into(), seeker.step)
                    }
                }
                .into();
            }
            if self.tick < shot.landing {
                return true;
            }
            self.land_shot(*shot, ShotStage::Landed);
            false
        });
        self.pending_shots = shots;
    }

    fn missed_ground(
        &self,
        shot: &PendingShot,
        radius: f32,
        obstruction: Option<f32>,
    ) -> Option<Point> {
        // A dodge can leave the original firing solution on open ground.
        // Never chase the escaping unit or steer towards its new position.
        let Some(hull) = obstruction else {
            return Some(shot.intercept);
        };
        // Fall short on the incoming line first. If blocked, search wider
        // angles in mirrored pairs, favouring the opposite side.
        // The local seed keeps the match's next accuracy roll untouched.
        let mut seed = shot.landing ^ shot.gun.id.rotate_left(16);
        let side = if draw(&mut seed) < 0.5 { -1. } else { 1. };
        let drift = 0.125 * draw(&mut seed);
        let near = hull + radius + 2. + 3. * draw(&mut seed);
        let aim = Vec2::from(shot.intercept);
        let incoming = aim - Vec2::from(shot.gun.origin);
        let forward = incoming.normalize_or(Vec2::X);
        let range = incoming.length();
        for reach in [near, near + radius + 4.] {
            for (angle, first) in [
                (drift, side),
                (drift + 0.5, -side),
                (drift + 1., -side),
                (std::f32::consts::FRAC_PI_2, -side),
            ] {
                let (across, short) = angle.sin_cos();
                if short * reach > range {
                    continue;
                }
                for sign in [first, -first] {
                    let dir = forward.perp() * (across * sign) - forward * short;
                    let point = (aim + dir * reach).to_array();
                    if self.map().ground(point)
                        && self.map().shore(point) >= 0.
                        && self.building_at(point).is_none()
                        && self.obstructing_hull(point, radius).is_none()
                    {
                        return Some(point);
                    }
                }
            }
        }
        // A packed formation or a blocked map corner can leave no nearby
        // soil. Never manufacture a second hit or dig through a vehicle.
        None
    }

    fn land_shot(&mut self, shot: PendingShot, stage: ShotStage) -> Outcome {
        let w = &catalog().units[shot.source.unit.kind].weapons[shot.source.slot];
        let ground_radius = w.terrain_destruction.filter(|_| !shot.airborne_target);
        let ground_strike = ground_radius.is_some();
        let mark = match shot.aim {
            Aim::Unit(_)
                if shot.guidance.is_some_and(|g| {
                    matches!(g.tracking, Tracking::Homing { decoy: Some(_), .. })
                }) =>
            {
                Mark::Ground(shot.intercept)
            }
            Aim::Unit(id) => match self.index(id).filter(|&j| self.units[j].present()) {
                // A dead target cannot be hit twice. A bomb already in
                // flight still reaches the ground at its intercept.
                None if ground_strike => Mark::Ground(shot.intercept),
                None => return Outcome::Miss,
                Some(j)
                    if stage == ShotStage::Landed
                        && distance(self.units[j].pos, shot.intercept)
                            > self.units[j].contact_radius() =>
                {
                    Mark::Ground(shot.intercept)
                }
                Some(j) => Mark::Unit(j),
            },
            Aim::Structure(b) if self.buildings[b] > 0. => Mark::Structure(b),
            Aim::Structure(_) if ground_strike => Mark::Ground(shot.intercept),
            Aim::Structure(_) => return Outcome::Miss,
            // Resolve a deliberate shot into the hull before looking for a
            // nearby squad. A missed shot at a moving unit cannot retarget.
            Aim::Ground(p)
                if w.can_breach()
                    && let Some(i) = self.nearest_wreck(p, 0.) =>
            {
                Mark::Wreck(i)
            }
            Aim::Ground(p) => self
                .units
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    t.id != shot.gun.id && t.present() && !t.airborne() && distance(t.pos, p) <= 6.
                })
                .min_by_key(|(_, t)| (distance(t.pos, p).to_bits(), t.id))
                .map(|(j, _)| Mark::Unit(j))
                .or_else(|| self.building_at(p).map(Mark::Structure))
                .unwrap_or(Mark::Ground(p)),
        };
        let mut impacts = self.combat_history.as_ref().map(|_| {
            let pos = mark.pos(self);
            let target = match mark {
                Mark::Unit(j) => Some(&self.units[j]),
                _ => None,
            };
            self.observe_impacts(target, pos)
        });
        // A spotter killed by this impact still witnessed the strike.
        let excavation =
            ground_radius.filter(|_| !matches!(mark, Mark::Unit(j) if self.units[j].airborne()));
        let obstruction = excavation.and_then(|r| self.obstructing_hull(shot.intercept, r));
        let seen =
            [0, 1].map(|team| excavation.is_some() && self.observes_ground(team, shot.intercept));
        let mut outcome = Outcome::Unaffected;
        for _ in 0..w.count {
            outcome = outcome.max(self.resolve_impact(shot.gun, mark, shot.range, w, None));
            if outcome == Outcome::Destroyed {
                if let Mark::Wreck(i) = mark {
                    self.wrecks.remove(i);
                }
                break;
            }
        }
        if let Some(radius) = excavation
            && outcome == Outcome::Miss
        {
            let point = self.missed_ground(&shot, radius, obstruction);
            // A miss kills no observers. Recheck the displaced point, which
            // may have crossed a sight line, before changing the terrain.
            let ground = [0, 1].map(|team| point.filter(|&p| self.observes_ground(team, p)));
            if let Some(hits) = &mut impacts {
                // Seeing bare earth may reveal a hole but cannot associate
                // a hidden intercept with an observed muzzle.
                for (hit, pos) in hits.iter_mut().zip(ground) {
                    *hit = hit.and(pos).map(|pos| Impact {
                        pos,
                        unit: None,
                        outcome,
                    });
                }
            }
            if let Some(pos) = point {
                self.dig_clear_ground(radius, pos, ground.map(|p| p.is_some()));
            }
        } else if let Some(radius) = excavation
            && obstruction.is_none()
        {
            self.dig_clear_ground(radius, shot.intercept, seen);
        }
        if let Some(hits) = impacts {
            let reports = [0, 1].map(|team| {
                // Only pair an impact with a muzzle this seat saw at launch.
                let known = team == shot.gun.team || shot.observed;
                CombatEvent {
                    id: 0,
                    tick: self.tick,
                    source: (known && (hits[team].is_some() || stage == ShotStage::Instant))
                        .then_some(Launch {
                            stage,
                            ..shot.source
                        }),
                    impact: hits[team],
                }
            });
            self.record_discharge(reports, outcome);
        }
        outcome
    }
}

#[cfg(test)]
fn incoming_round() -> State {
    let mut s = State::default();
    s.enable_combat_feedback();
    s.phase = Phase::Playing;
    s.tick = 300 * HZ;
    s.rng = 4;
    for (team, name, x) in [
        (0, "sdf_behemoth", -3555.),
        (1, "vanguard_hunter_tank", -3460.),
    ] {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        s.units.push(Unit {
            id: team as u32 + 1,
            team,
            owner: team,
            kind,
            pos: [x, 812.],
            hp: catalog().units[kind].hp,
            morale: if team == 0 { 52. } else { 100. },
            ..Default::default()
        });
    }
    s.fire_direct(0, 0, Mark::Unit(1), false);
    assert!(s.for_seat(0).combat.last().unwrap().impact.is_none());
    s.tick = s.pending_shots[0].landing;
    s
}

#[test]
fn an_excavating_miss_reports_the_ground_contact_instead_of_a_second_hull_strike() {
    let mut s = incoming_round();
    let health = s.units[1].hp;
    let mut expected = s.rng;
    draw(&mut expected);
    let mut unobserved = s.clone();
    unobserved.combat_history = None;
    for state in [&mut s, &mut unobserved] {
        state.land_shots();
        assert_eq!(state.rng, expected, "scatter must not reroll the match");
        assert_eq!(state.units[1].hp, health);
        assert_eq!(state.terrain.craters().len(), 1);
    }
    let crater = s.terrain.craters()[0];
    assert!(
        distance(crater.pos, s.units[1].pos) > crater.radius + movement::hull_radius(&s.units[1]),
        "a miss must clear the Hunter's tracks"
    );
    assert_eq!(unobserved.terrain.craters()[0], crater);
    for team in [0, 1] {
        let report = s.for_seat(team);
        let impact = report.combat.last().unwrap().impact.unwrap();
        assert_eq!(impact.outcome, Outcome::Miss);
        assert_eq!(impact.pos, crater.pos);
        assert_eq!(
            impact.unit, None,
            "a unit mark causes secondary scatter away from the crater"
        );
    }
}

#[test]
fn a_moving_target_can_leave_the_intercept_or_be_replaced_by_another_hull() {
    let mut clear = incoming_round();
    let p = clear.pending_shots[0].intercept;
    clear.units[1].pos[1] += 60.;
    let mut blocked = clear.clone();
    blocked.units.push(Unit {
        id: 3,
        pos: p,
        ..blocked.units[1].clone()
    });
    clear.land_shots();
    assert_eq!(clear.terrain.craters()[0].pos, p);
    blocked.land_shots();
    let bowl = blocked.terrain.craters()[0];
    assert!(distance(bowl.pos, p) > bowl.radius + movement::hull_radius(&blocked.units[2]));
    assert_eq!(blocked.units[2].hp, clear.units[1].hp);
}

#[test]
fn an_unobstructed_short_round_stays_on_the_incoming_line() {
    let mut s = incoming_round();
    s.land_shots();
    let [x, z] = s.terrain.craters()[0].pos;
    assert!(x > s.units[0].pos[0] && x < s.units[1].pos[0]);
    assert!((z - s.units[1].pos[1]).abs() < 2.);
}

#[test]
fn a_point_blank_miss_never_lands_behind_the_gun() {
    let s = incoming_round();
    let mut shot = s.pending_shots[0];
    shot.gun.origin = [shot.intercept[0] - 2., shot.intercept[1]];
    let point = s.missed_ground(&shot, 6., Some(7.5)).unwrap();
    assert!(point[0] >= shot.gun.origin[0]);
}

#[test]
fn a_neighbour_on_the_preferred_side_forces_a_clear_miss_on_the_other_side() {
    let mut s = incoming_round();
    let mut alone = s.clone();
    alone.land_shots();
    let first = alone.terrain.craters()[0];
    s.units.push(Unit {
        id: 3,
        pos: first.pos,
        ..s.units[1].clone()
    });
    s.land_shots();
    let second = s.terrain.craters()[0];
    assert!((second.pos[1] - s.units[1].pos[1]) * (first.pos[1] - s.units[1].pos[1]) < 0.);
    for unit in &s.units {
        assert!(distance(unit.pos, second.pos) > second.radius + movement::hull_radius(unit));
    }
}

#[test]
fn a_packed_formation_leaves_no_safe_place_for_a_near_miss_to_dig() {
    let mut s = incoming_round();
    let centre = Vec2::from(s.units[1].pos);
    for i in 0..8 {
        let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        s.units.push(Unit {
            id: 3 + i,
            pos: (centre + dir * 21.).into(),
            ..s.units[1].clone()
        });
    }
    s.land_shots();
    assert!(s.terrain.craters().is_empty());
    assert_eq!(s.units[1].hp, s.units[2].hp);
}

#[test]
fn a_dodging_aircraft_does_not_redirect_a_round_into_the_tank_below() {
    let mut s = incoming_round();
    s.pending_shots.clear();
    s.units.push(Unit {
        id: 3,
        ..s.units[1].clone()
    });
    s.units[1].kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "vanguard_raven_hunter")
        .unwrap();
    assert!(s.units[1].airborne());
    s.fire_direct(0, 0, Mark::Unit(1), false);
    s.units[1].pos[0] += 60.;
    s.tick = s.pending_shots[0].landing;
    s.land_shots();
    assert!(s.terrain.craters().is_empty());
    assert_eq!(s.units[2].hp, s.units[2].data().hp);
}

#[test]
fn smoke_over_the_displaced_ground_hides_the_new_hole_and_impact() {
    let mut s = incoming_round();
    let mut clear = s.clone();
    clear.land_shots();
    let pos = clear.terrain.craters()[0].pos;
    s.smoke.push(SmokeScreen {
        team: 1,
        // Only the edge of the cloud covers the shorter shot. Leave the
        // nearby sight line from the gun to the tank open.
        pos: [
            pos[0],
            pos[1] + 3.95 * (pos[1] - s.units[1].pos[1]).signum(),
        ],
        radius: 4.,
        start: s.tick,
        end: s.tick + HZ,
    });
    assert!(s.observes_ground(0, s.units[1].pos));
    assert!(!s.observes_ground(0, pos));
    s.land_shots();
    assert_eq!(s.terrain, clear.terrain);
    let view = s.for_seat(0);
    assert!(view.terrain.craters().is_empty());
    assert!(view.combat.iter().all(|event| event.impact.is_none()));
}

#[test]
fn seeing_the_soil_alone_does_not_pair_a_hidden_intercept_with_a_muzzle() {
    let mut s = incoming_round();
    let mut clear = s.clone();
    clear.land_shots();
    let pos = clear.terrain.craters()[0].pos;
    s.smoke.push(SmokeScreen {
        team: 1,
        pos: s.units[1].pos,
        radius: 4.,
        start: s.tick,
        end: s.tick + HZ,
    });
    assert!(!s.visible(&s.units[1]));
    assert!(s.observes_ground(0, pos));
    s.land_shots();
    let view = s.for_seat(0);
    assert_eq!(view.units.len(), 1);
    assert!(view.combat.iter().all(|event| event.impact.is_none()));
    assert_eq!(view.terrain.craters()[0].pos, pos);
}
