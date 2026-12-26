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
                Mark::Ground(p) => Aim::Ground(p),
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

    fn land_shot(&mut self, shot: PendingShot, stage: ShotStage) -> Outcome {
        let w = &catalog().units[shot.source.unit.kind].weapons[shot.source.slot];
        let ground_strike = w.terrain_destruction.is_some() && !shot.airborne_target;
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
        let reports = self.combat_history.as_ref().map(|_| {
            let pos = mark.pos(self);
            let target = match mark {
                Mark::Unit(j) => Some(&self.units[j]),
                _ => None,
            };
            let hits = self.observe_impacts(target, pos);
            [0, 1].map(|team| {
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
            })
        });
        // A spotter killed by this impact still witnessed the strike.
        let excavates = ground_strike && !matches!(mark, Mark::Unit(j) if self.units[j].airborne());
        let seen = [0, 1].map(|team| excavates && self.observes_ground(team, shot.intercept));
        let mut outcome = Outcome::Unaffected;
        for _ in 0..w.count {
            outcome = outcome.max(self.resolve_impact(shot.gun, mark, shot.range, w, None));
            if outcome == Outcome::Destroyed {
                break;
            }
        }
        if excavates {
            self.strike_terrain(w, shot.intercept, seen);
        }
        if let Some(reports) = reports {
            self.record_discharge(reports, outcome);
        }
        outcome
    }
}
