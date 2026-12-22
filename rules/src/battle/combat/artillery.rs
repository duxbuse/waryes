//! Launch spends ammunition. The fixed tick, independent of presentation
//! or a connected player, decides who is in the blast when the round lands.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingShell {
    gun: Gun,
    unit_kind: usize,
    slot: usize,
    kind: ShellKind,
    pub(super) aim: Point,
    tick: u32,
    pub(super) landing: u32,
    seconds: f32,
    smoke: bool,
}

impl PendingShell {
    fn trace(self, s: &State, team: usize) -> Option<ShellTrace> {
        if s.tick >= self.landing {
            return None;
        }
        let t = (s.tick - self.tick) as f32 / HZ as f32 / self.seconds;
        let from = glam::Vec2::from(self.gun.origin);
        let span = glam::Vec2::from(self.aim) - from;
        let [x, z] = (from + span * t).to_array();
        if self.gun.team != team && !s.observes_ground(team, [x, z]) {
            return None;
        }
        let start = s.map().height(self.gun.origin);
        let rise = s.map().height(self.aim) - start;
        let lift = self.kind.lift(span.length());
        let y = start + rise * t + lift * 4. * t * (1. - t);
        let tangent = glam::vec3(span.x, rise + lift * (4. - 8. * t), span.y);
        Some(ShellTrace {
            kind: self.kind,
            position: [x, y, z],
            direction: tangent.normalize_or(glam::Vec3::NEG_Y).to_array(),
        })
    }
}

impl State {
    /// A recon unit can guide any member of its team to a point inside
    /// its ground observation radius, even for fire on empty terrain.
    pub fn recon_guides(&self, team: usize, aim: Point) -> bool {
        self.units.iter().any(|u| {
            u.team == team
                && u.present()
                && u.data().category == "REC"
                && u.data()
                    .ground_sight()
                    .is_some_and(|r| distance(u.pos, aim) <= r)
        })
    }

    // A deliberate smoke mission fires one round from the selected tube.
    // Never let another mount substitute a damaging shot at this point.
    pub(super) fn fire_smoke(&mut self, i: usize, aim: Point, heading: f32) -> bool {
        let u = &mut self.units[i];
        let Some(slot) = u.smoke_mount(aim) else {
            return false;
        };
        let data = u.data();
        let weapon = &data.weapons[slot];
        let kind = ShellKind::from_weapon(&weapon.id).expect("smoke artillery");
        u.path.clear();
        u.aim += 1;
        u.weapons.resize(data.weapons.len(), WeaponState::default());
        if !weapon.turret {
            u.face_primary(aim, heading);
        }
        if !u.track(slot, None, TargetClass::Ground, aim, true) {
            return true;
        }
        u.discharge(slot);
        u.supply = 0;
        u.shot = Some((self.tick, aim));
        self.launch_shell(i, slot, kind, aim, false, true);
        false
    }

    pub(super) fn launch_shell(
        &mut self,
        i: usize,
        slot: usize,
        kind: ShellKind,
        aim: Point,
        moving: bool,
        smoke: bool,
    ) {
        let unit = &self.units[i];
        let gun = Gun::at_launch(unit, moving);
        let weapon = &unit.data().weapons[slot];
        let profile = weapon.artillery.expect("artillery weapon profile");
        let fraction = distance(gun.origin, aim) / weapon.range;
        let spread = profile.spread(fraction, self.recon_guides(gun.team, aim));
        // Sample once, uniformly by area. Only the host consumes random
        // numbers. Flight, sight, timing and damage share this endpoint.
        let angle = draw(&mut self.rng) * std::f32::consts::TAU;
        let offset = glam::Vec2::from_angle(angle) * (spread * draw(&mut self.rng).sqrt());
        let edge = glam::Vec2::splat(self.map().size * 0.5);
        let aim = (glam::Vec2::from(aim) + offset)
            .clamp(-edge, edge)
            .to_array();
        let seconds = kind.travel_seconds(distance(gun.origin, aim)).max(STEP);
        self.pending_shells.push(PendingShell {
            gun,
            unit_kind: unit.kind,
            slot,
            kind,
            aim,
            tick: self.tick,
            landing: self.tick + (seconds * HZ as f32).ceil() as u32,
            seconds,
            smoke,
        });
        if self.combat_history.is_some() {
            let seen = self.visible(unit);
            let source = Some(Launch {
                unit: unit.into(),
                slot,
            });
            let reports = [0, 1].map(|team| CombatEvent {
                id: 0,
                tick: self.tick,
                source: if seen || team == gun.team {
                    source
                } else {
                    None
                },
                impact: None,
            });
            self.record_discharge(reports, Outcome::Unaffected);
        }
    }

    pub(in crate::battle) fn shell_sightings(&self, team: usize) -> Vec<ShellTrace> {
        self.pending_shells
            .iter()
            .filter_map(|shell| shell.trace(self, team))
            .take(MAX_COMBAT_EVENTS)
            .collect()
    }

    pub(in crate::battle) fn land_shells(&mut self) {
        if self.pending_shells.is_empty() {
            return;
        }
        // Preserve launch order for simultaneous impacts. A later shot
        // can overtake a longer one, so the queue isn't sorted by arrival.
        let mut shells = std::mem::take(&mut self.pending_shells);
        shells.retain(|shell| {
            if shell.landing > self.tick {
                return true;
            }
            if shell.smoke {
                let effect = catalog().units[shell.unit_kind].weapons[shell.slot]
                    .smoke
                    .expect("smoke load");
                self.smoke.push(SmokeScreen {
                    pos: shell.aim,
                    team: shell.gun.team,
                    radius: effect.radius,
                    start: self.tick,
                    end: self.tick + (effect.duration * HZ as f32) as u32,
                });
            } else {
                self.detonate(*shell);
            }
            false
        });
        self.pending_shells = shells;
    }

    fn report_impact(&mut self, seen: [bool; 2], impact: Impact) {
        if let Some(history) = &mut self.combat_history {
            for (stream, visible) in Arc::make_mut(history).iter_mut().zip(seen) {
                if visible {
                    stream.push(CombatEvent {
                        id: 0,
                        tick: self.tick,
                        source: None,
                        impact: Some(impact),
                    });
                }
            }
        }
    }

    fn detonate(&mut self, shell: PendingShell) {
        let weapon = &catalog().units[shell.unit_kind].weapons[shell.slot];
        let radius = weapon
            .artillery
            .expect("artillery weapon profile")
            .blast_radius;
        let range = distance(shell.gun.origin, shell.aim);
        let feedback = self.combat_history.is_some();
        let ground = [0, 1].map(|team| feedback && self.observes_ground(team, shell.aim));
        self.report_impact(
            ground,
            Impact {
                pos: shell.aim,
                unit: None,
                outcome: Outcome::Detonation {
                    kind: shell.kind,
                    radius,
                },
            },
        );

        let radius = f32::from(radius);
        // Snapshot sight before any casualties. Ground sight alone must
        // never confirm a concealed occupant or give away a hidden gun.
        let mut targets = Vec::new();
        for (j, u) in self.units.iter().enumerate() {
            if !u.present() || u.airborne() {
                continue;
            }
            let offset = distance(u.pos, shell.aim);
            if offset >= radius {
                continue;
            }
            let spotted = feedback && self.visible(u);
            let seen = [0, 1].map(|team| team == u.team || spotted);
            targets.push((Mark::Unit(j), 1. - offset / radius, seen));
        }
        // Occupants receive the protection of intact cover. Apply the
        // same wave to the nearest wall of each site after its occupants.
        let map = self.map();
        let nearby = map.structures_near(shell.aim, radius);
        for b in nearby
            .into_iter()
            .chain(map.site_count()..self.buildings.len())
        {
            let Some(site) = self.building(b).filter(|site| site.hp > 0.) else {
                continue;
            };
            let offset = site.distance_to(shell.aim);
            if offset < radius {
                let seen = if offset == 0. {
                    ground
                } else {
                    [0, 1].map(|team| feedback && self.observes_ground(team, site.pos))
                };
                targets.push((Mark::Structure(b), 1. - offset / radius, seen));
            }
        }

        let rolls: Vec<_> = (0..weapon.count)
            .map(|_| BlastRoll {
                accuracy: draw(&mut self.rng),
                penetration: draw(&mut self.rng),
                critical: draw(&mut self.rng),
            })
            .collect();
        for (mark, falloff, seen) in targets {
            let pos = mark.pos(self);
            let unit = match mark {
                Mark::Unit(j) => Some(CombatUnit::from(&self.units[j])),
                _ => None,
            };
            let mut gun = shell.gun;
            gun.power *= falloff;
            let mut outcome = Outcome::Unaffected;
            for &roll in &rolls {
                outcome = outcome.max(self.resolve_impact(gun, mark, range, weapon, Some(roll)));
                if outcome == Outcome::Destroyed {
                    break;
                }
            }
            if outcome != Outcome::Unaffected {
                self.report_impact(seen, Impact { pos, unit, outcome });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery() -> State {
        let mut s = State::default();
        s.units.push(Unit {
            id: 1,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_tremor_cannon")
                .unwrap(),
            pos: [-8000., 0.],
            hp: 10.,
            morale: 100.,
            ..Default::default()
        });
        s
    }

    #[test]
    fn artillery_rounds_scatter_independently_and_replay_from_the_match_seed() {
        let fire = |mut s: State| {
            for _ in 0..32 {
                s.launch_shell(0, 0, ShellKind::Howitzer, [8000., 0.], false, false);
            }
            s.pending_shells
        };
        let group = fire(battery());
        assert_eq!(group, fire(battery()));
        assert!(group.windows(2).all(|pair| pair[0].aim != pair[1].aim));
    }
    #[test]
    fn only_live_deployed_friendly_recon_in_range_guides_a_shell() {
        let mut s = battery();
        let aim = [0., 0.];
        let scout = Unit {
            id: 2,
            team: 0,
            owner: 2,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_scout_walker")
                .unwrap(),
            hp: 1.,
            ..Default::default()
        };
        let sight = scout.data().ground_sight().unwrap();
        s.units.push(scout.clone());
        s.units[1].pos = [sight, 0.];
        assert!(s.recon_guides(0, aim));
        assert!(!s.recon_guides(1, aim));
        for ineligible in [
            Unit {
                pos: [sight + 1., 0.],
                ..scout.clone()
            },
            Unit {
                team: 1,
                ..scout.clone()
            },
            Unit {
                mounted: Some(1),
                ..scout.clone()
            },
            Unit {
                hp: 0.,
                ..scout.clone()
            },
            Unit {
                kind: s.units[0].kind,
                ..scout
            },
        ] {
            s.units[1] = ineligible;
            assert!(!s.recon_guides(0, aim));
        }
    }

    #[test]
    fn fire_at_the_edge_stays_on_the_board_and_inside_the_spread_circle() {
        let mut s = battery();
        let edge = s.map().size * 0.5;
        let aim = [edge, edge];
        let profile = s.units[0].data().weapons[0].artillery.unwrap();
        for _ in 0..64 {
            s.launch_shell(0, 0, ShellKind::Howitzer, aim, false, false);
            let p = s.pending_shells.last().unwrap().aim;
            assert!(p[0] <= edge && p[1] <= edge && distance(p, aim) <= profile.max_spread);
        }
    }

    #[test]
    fn a_unit_thirty_metres_from_the_actual_landing_is_only_in_the_howitzer_blast() {
        for (name, kind, expected) in [
            ("sdf_mortar_team", ShellKind::Mortar, false),
            ("sdf_tremor_cannon", ShellKind::Howitzer, true),
        ] {
            let mut s = battery();
            s.units[0].kind = catalog().units.iter().position(|u| u.id == name).unwrap();
            s.units[0].pos = [-4000., 0.];
            s.launch_shell(0, 0, kind, [0., 0.], false, false);
            let shell = s.pending_shells[0];
            let [x, z] = shell.aim;
            s.units.push(Unit {
                id: 2,
                team: 1,
                owner: 1,
                pos: [x + 30., z],
                hp: 1000.,
                morale: 100.,
                ..s.units[0].clone()
            });
            s.tick = shell.landing;
            s.land_shells();
            assert_eq!(s.units[1].hp < 1000., expected);
            assert_eq!(s.units[1].morale < 100., expected);
        }
    }
}
