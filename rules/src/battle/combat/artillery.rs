//! Launch spends ammunition. The fixed tick, independent of presentation
//! or a connected player, decides who is in the blast when the round lands.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingShell {
    gun: Gun,
    unit_kind: usize,
    slot: usize,
    kind: ShellKind,
    pub(in crate::battle) aim: Point,
    tick: u32,
    pub(in crate::battle) landing: u32,
    seconds: f32,
    smoke: bool,
    reported: bool,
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
        // The first airborne sample is one tick past the muzzle. Never
        // send a hidden gun's exact launch point as a shell sighting.
        if self.gun.team != team && (s.tick == self.tick || !s.observes_shell(team, [x, z])) {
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
    // Share airborne contacts across the team without granting sight of
    // the ground below. Counter-battery crews scan out to weapon range.
    fn observes_shell(&self, team: usize, pos: Point) -> bool {
        self.units.iter().any(|u| {
            if u.team != team || !u.present() || u.train() {
                return false;
            }
            let d = distance(u.pos, pos);
            u.data().ground_sight().is_some_and(|r| d <= r)
                || u.observes_shells() && d <= u.data().weapons[0].range
        })
    }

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
        u.weapons.resize(data.weapons.len(), WeaponState::default());
        if u.is_battery() && slot == 0 && !u.prepare_battery(Some(aim)) {
            return true;
        }
        u.aim += 1;
        if !weapon.turret && !u.is_battery() {
            u.face_primary(aim, heading);
        }
        if !u.track(slot, None, TargetClass::Ground, aim, true) {
            return true;
        }
        u.discharge(slot);
        // Smoke is a single charge, not an interrupted high-explosive salvo.
        u.weapons[slot].left = 0;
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
        if self.units[i].is_battery() {
            self.battery_fired(i);
        }
        let unit = &self.units[i];
        let gun = Gun::at_launch(unit, moving);
        let spread = self.shell_spread(unit, slot, aim, unit.battery.automatic);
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
            reported: false,
        });
        if self.combat_history.is_some() {
            let seen = self.visible(unit);
            let source = Some(Launch::new(unit.into(), slot));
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

    pub(in crate::battle) fn observe_incoming(&mut self) {
        if self.pending_shells.is_empty() {
            return;
        }
        let mut watching = [false; 2];
        for gun in &self.units {
            if gun.observes_shells() {
                watching[gun.team] = true;
            }
        }
        for i in 0..self.pending_shells.len() {
            let shell = self.pending_shells[i];
            let team = 1 - shell.gun.team;
            if !watching[team] || shell.reported {
                continue;
            }
            if shell.trace(self, team).is_none() {
                continue;
            }
            // One sighting identifies the trajectory's fixed start. Never
            // look up the firing unit again, even if it is still present.
            self.pending_shells[i].reported = true;
            self.answer_incoming(team, shell.gun.origin);
        }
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
                    end: self.tick + effect.duration_ticks(),
                });
            } else {
                self.detonate(*shell);
            }
            false
        });
        self.pending_shells = shells;
    }

    pub(super) fn report_impact(&mut self, seen: [bool; 2], impact: Impact) {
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

    pub(super) fn blast_targets(
        &self,
        centre: Point,
        radius: f32,
        ground: [bool; 2],
    ) -> Vec<(Mark, f32, [bool; 2])> {
        let feedback = self.combat_history.is_some();
        // Snapshot sight before any casualties. Ground sight alone must
        // never confirm a concealed occupant or give away a hidden gun.
        let mut targets = Vec::new();
        for (j, u) in self.units.iter().enumerate() {
            if !u.present() || u.airborne() {
                continue;
            }
            let offset = distance(u.pos, centre);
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
        let nearby = map.structures_near(centre, radius);
        for b in nearby
            .into_iter()
            .chain(map.site_count()..self.buildings.len())
        {
            let Some(site) = self.building(b).filter(|site| site.hp > 0.) else {
                continue;
            };
            let offset = site.distance_to(centre);
            if offset < radius {
                let seen = if offset == 0. {
                    ground
                } else {
                    [0, 1].map(|team| feedback && self.observes_ground(team, site.pos))
                };
                targets.push((Mark::Structure(b), 1. - offset / radius, seen));
            }
        }
        targets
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
        let excavation = weapon
            .terrain_destruction
            .filter(|&r| self.obstructing_hull(shell.aim, r).is_none());
        let mut targets = self.blast_targets(shell.aim, radius, ground);
        // Sample hulls before casualties and apply the wave after infantry.
        // All wrecks under the blast share the roll used for nearby walls.
        for (i, wreck) in self.wrecks.iter().enumerate() {
            let offset = (distance(wreck.pos, shell.aim) - wreck.radius()).max(0.);
            if wreck.tick < self.tick && offset < radius {
                let seen = [0, 1].map(|team| feedback && self.observes_ground(team, wreck.pos));
                targets.push((Mark::Wreck(i), 1. - offset / radius, seen));
            }
        }
        let rolls: Vec<_> = (0..weapon.count)
            .map(|_| BlastRoll {
                centre: shell.aim,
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
        // Keep indices stable until every target in the wave has resolved.
        self.wrecks.retain(|w| w.hp > 0.);
        if let Some(r) = excavation {
            self.dig_clear_ground(r, shell.aim, ground);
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
    fn a_heavy_shell_removes_the_trunk_on_landing_and_deepens_the_same_hole() {
        let mut s = battery();
        let mut tree = None;
        s.map().visit_trees(
            glam::vec2(-4150., 170.),
            glam::vec2(-4000., 260.),
            true,
            |p, _, _| tree = Some(p.to_array()),
        );
        let p = tree.unwrap();
        assert!(!s.map().walkable(p));
        let ground = s.map().height(p);
        s.launch_shell(0, 0, ShellKind::Howitzer, p, false, false);
        let mut shell = s.pending_shells[0];
        shell.aim = p;
        s.pending_shells[0] = shell;
        s.tick = shell.landing - 1;
        s.land_shells();
        assert!(!s.map().walkable(p));
        s.tick += 1;
        s.land_shells();
        assert!(s.map().walkable(p));
        assert_eq!(s.terrain.craters().len(), 1);
        let mut remaining = 0;
        s.map().visit_trees(
            glam::Vec2::from(p) - 1.,
            glam::Vec2::from(p) + 1.,
            true,
            |_, _, _| remaining += 1,
        );
        assert_eq!(remaining, 0);
        let [x, z] = p;
        assert!(s.map().segment_open([x - 2., z], [x + 2., z]));
        assert!(!s.map().route([x - 2., z], p, false).is_empty());
        let bottom = s.map().height(p);
        assert!(bottom < ground);
        s.detonate(shell);
        assert!(s.map().height(p) < bottom);
    }

    #[test]
    fn terrain_destruction_does_not_apply_to_smoke_from_the_same_gun() {
        let mut s = battery();
        s.launch_shell(0, 0, ShellKind::Howitzer, [-8600., -200.], false, true);
        s.tick = s.pending_shells[0].landing;
        s.land_shells();
        assert!(!s.smoke.is_empty());
        assert!(s.terrain.craters().is_empty());
    }

    #[test]
    fn one_sighting_pinpoints_every_shell_family_on_either_side_of_the_crest() {
        use ShellKind::*;
        for kind in [Howitzer, Mortar, Rocket, Missile, Plasma, Ion] {
            let mut s = battery();
            let origin = [-8017., 8.];
            s.units[0].pos = origin;
            s.launch_shell(0, 0, kind, [-1200., 1700.], false, false);
            let shell = s.pending_shells[0];
            // The launcher has gone. Only the shell and the observer remain.
            let defender = &mut s.units[0];
            defender.team = 1;
            defender.owner = 1;
            defender.id = 2;
            defender.pos = [1000., 0.];
            defender.battery = Battery::default();
            defender.battery.counter_battery = true;
            defender.ammo = vec![3];
            for tick in [shell.tick + 1, shell.landing - 1] {
                let mut observed = s.clone();
                observed.tick = tick;
                observed.observe_incoming();
                assert_eq!(
                    observed.units[0].orders,
                    [Action::AttackGround(origin)],
                    "{kind:?} at tick {tick}"
                );
            }
        }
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
