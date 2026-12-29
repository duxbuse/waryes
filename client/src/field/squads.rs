//! Close-range models follow the squad's march or their individual shelter
//! positions in playable metres. The command and fog anchor stays put.
mod hulls;
use super::*;
use hulls::Hulls;
use std::f32::consts::TAU;

pub(crate) type Squads = Sightings<Squad>;

#[derive(Default)]
pub(crate) struct Squad {
    anchor: Vec2,
    members: Vec<Soldier>,
    age: f32,
    march: f32,
    heading: f32,
    inside: bool,
    flight_ticks: u32,
    pulse: Option<JumpPulse>,
    // A short-lived copy of the last rendered kit. No muzzle tips,
    // weapon state or unit references survive a confirmed loss.
    parts: Vec<(usize, Transform, bool)>,
    kind: usize,
    tick: u32,
    loss: Option<u32>,
}

#[derive(Clone, Copy)]
struct JumpPulse {
    takeoff: bool,
    at: Vec2,
    lift: f32,
    age: f32,
    team: usize,
    phase: f32,
}

impl JumpPulse {
    fn compression(self, phase: f32) -> f32 {
        // Quick flex, then a slower recovery. The two troopers carry
        // different loads and reach the bottom a few frames apart.
        let peak = 0.084 + 0.021 * phase.sin();
        if self.age < peak {
            1. - 0.68 * (1. - self.age / peak).powi(2)
        } else {
            let t = ((self.age - peak) / 0.28).min(1.);
            1. - t * t * (3. - 2. * t)
        }
    }

    fn wash(self, g: &Game, air: &mut atmosphere::Air, spread: f32, size: f32) {
        let t = self.age / 0.74;
        if t >= 1. {
            return;
        }
        let scale = g.scale();
        let tint = match g.map_id() {
            2 => vec3(0.74, 0.39, 0.18),
            3 => vec3(0.81, 0.88, 0.96),
            _ => vec3(0.58, 0.43, 0.27),
        };
        // Break the outward-moving edge into tufts instead of drawing a
        // circle through the formation. The slowest particles climb highest.
        let count = if g.settings.quality == settings::Quality::Low {
            6
        } else {
            14
        };
        for i in 0..count {
            let angle = self.phase + i as f32 * 2.4;
            let speed = 0.5 + 0.5 * (angle * 3.3).sin();
            let distance = 0.86 + speed * 0.52 + (1.92 + 1.41 * speed) * spread;
            let p = (self.at + Vec2::from_angle(angle) * distance * size) * scale;
            let radius = (0.64 + speed * 0.36 + t * 1.12) * scale * size;
            // Keep the opaque core clear of the ground as the plume rolls.
            let rise = 0.45 * radius + (0.65 - speed * 0.55) * t * scale;
            let centre = vec3(p.x, terrain::surface(g, p) + self.lift * scale + rise, p.y);
            air.billow(
                centre,
                radius,
                tint * (0.73 + 0.36 * speed),
                0.74 * (1. - t).powi(2),
                Some(angle + t * (speed - 0.5) * 2.),
            );
        }
    }
}

struct Soldier {
    pos: Vec2,
    slot: Vec2,
    pose: motion::Pose,
    phase: f32,
    settled: f32,
    duck: f32,
    show: bool,
    turn: Option<Vec2>,
}

impl Squads {
    pub(super) fn near(g: &Game, p: Vec2) -> bool {
        !models::Kind::Squad.uses_icon(g.metres_per_pixel())
            && g.visible_world()
                .inflate(40. * g.scale())
                .contains(p * g.scale())
    }

    pub(super) fn inside(&mut self, u: &Unit) {
        self.current.insert(
            u.id,
            Squad {
                anchor: u.pos.into(),
                inside: true,
                ..default()
            },
        );
    }

    pub(super) fn update(&mut self, g: &Game, u: &Unit, anchor: Vec2, dt: f32) -> &mut Squad {
        let mut squad = self
            .previous
            .remove(&u.id)
            .filter(|s| s.loss.is_none() && (s.inside || !position_jump(u, anchor - s.anchor)))
            .unwrap_or_else(|| Squad {
                anchor,
                heading: u.heading,
                flight_ticks: u.close.flight_ticks,
                ..default()
            });
        squad.advance(g, u, anchor, dt);
        squad.kind = u.kind;
        squad.tick = g.state().tick;
        self.current.entry(u.id).or_insert(squad)
    }

    pub(super) fn fallen(
        &mut self,
        g: &Game,
        roll: usize,
        mut place: impl FnMut(usize, Transform, u32),
    ) {
        for fx in &g.feedback.active {
            let Some(hit) = fx
                .event
                .impact
                .filter(|h| h.outcome == isle_rules::Outcome::Destroyed)
            else {
                continue;
            };
            let Some(unit) = hit.unit.filter(|u| !u.airborne) else {
                continue;
            };
            let Some(mut squad) = self.previous.remove(&unit.id) else {
                continue;
            };
            let age = fx.impact_age();
            if squad.parts.is_empty()
                || squad.kind != unit.kind
                || self.current.contains_key(&unit.id)
                || !Self::near(g, squad.anchor)
                || squad.anchor.distance(hit.pos.into()) > 8.
                || age >= feedback::GROUND_LOSS_DURATION
                || match squad.loss {
                    Some(id) => id != fx.event.id,
                    None => squad.tick.abs_diff(fx.event.tick) > isle_rules::COMBAT_WINDOW,
                }
            {
                continue;
            }
            squad.loss = Some(fx.event.id);
            squad.members.clear();
            let mut seed = feedback::shot_seed(fx.event.id);
            let mut fall = Transform::IDENTITY;
            for &(part, pose, body) in &squad.parts {
                if body {
                    // The body starts each articulated figure. Turn the
                    // whole kit about its own boots, staggered by member.
                    seed = (seed + 0.618).fract();
                    let t = (age - seed * 0.095).max(0.);
                    let u = (t / (0.36 + 0.1 * seed)).min(1.);
                    let sink = ((age - 0.57) / 0.31).clamp(0., 1.).powi(2);
                    let k = pose.scale.x;
                    let dir = Quat::from_rotation_y(TAU * seed) * Vec3::X;
                    let turn =
                        Quat::from_axis_angle(Vec3::Y.cross(dir), u * u * (3. - 2. * u) * 1.48);
                    let lift = k * (0.16 * u * u - 1.15 * sink);
                    let pivot = pose.translation;
                    fall = Transform::from_translation(pivot - turn * pivot + Vec3::Y * lift)
                        .with_rotation(turn);
                    if t > 0.065 {
                        let v = ((t - 0.065) / 0.48).min(1.);
                        let rise = 1.04 + 0.33 * v - 1.25 * v * v - sink;
                        let scatter = dir.cross(Vec3::Y) * (0.12 + v * (0.6 + seed));
                        let gear =
                            Transform::from_translation(pivot + (scatter + Vec3::Y * rise) * k)
                                .with_rotation(
                                    Quat::from_rotation_y(TAU * seed)
                                        * Quat::from_rotation_x(TAU * v),
                                )
                                .with_scale(Vec3::splat(k * 0.74));
                        place(roll, gear, 0);
                    }
                }
                place(part, fall * pose, 0);
            }
            self.current.insert(unit.id, squad);
        }
    }
}

// Choose a gate on the same side as the dismount. The simulation can put
// passengers on either side of a vehicle when its rear is obstructed.
fn exit_point(map: &maps::Map, from: Vec2, to: Vec2) -> Vec2 {
    let ramp = from.move_towards(to, 2.5);
    if map.segment_open(from.into(), ramp.into()) {
        ramp
    } else {
        map.nearby_ground(from.into()).map_or(to, Vec2::from)
    }
}

struct Approach {
    door: Vec2,
    progress: f32,
}

/// One file through a shared doorway. Each soldier gets 45% of the
/// boarding time and the other 55% staggers the ranks.
pub(super) fn file_progress(progress: f32, i: usize, count: usize) -> f32 {
    let rank = i as f32 / count as f32;
    ((progress - rank * 0.55) / 0.45).clamp(0., 1.)
}

fn approach(g: &Game, u: &Unit, p: Vec2) -> Option<Approach> {
    let (door, progress) = match u.orders.first()? {
        Command::Mount(id) => {
            let carrier = g.unit(*id)?;
            let centre = g.displayed.get(id).copied().unwrap_or(carrier.pos.into());
            let d = p.distance(centre);
            if d > 13. || carrier.airborne() {
                return None;
            }
            (exit_point(g.map(), centre, p), (13. - d) / 10.)
        }
        Command::Garrison(id) => {
            let site = g.state().building(*id)?;
            let entry = Vec2::from(g.map().nearby_ground(site.pos)?);
            let d = entry.distance(p);
            if d > 14. {
                return None;
            }
            let elapsed = u.elapsed as f32 / catalog().units[u.kind].entry_ticks() as f32;
            (entry, ((12. - d) / 12.).max(0.) * 0.38 + elapsed * 0.68)
        }
        _ => return None,
    };
    Some(Approach {
        door,
        progress: progress.clamp(0., 1.),
    })
}

impl Squad {
    pub(super) fn jump_wash(
        &self,
        g: &Game,
        air: &mut atmosphere::Air,
        tracks: Option<&mut terrain::trampling::Tracks>,
    ) {
        let Some(pulse) = self.pulse else { return };
        let spread = 1. - (1. - pulse.age / 0.58).max(0.).powi(3);
        let at = pulse.at;
        let strength = if pulse.takeoff { 0.78 } else { 1. };
        if let Some(tracks) = tracks {
            tracks.press(
                at,
                at,
                (1.78 + 2.74 * spread) * strength,
                (1. - pulse.age).powi(2) * strength,
            );
        }
        // Give the expanding edge room to clear the 22 x 16 px counter.
        // Grass still bends only within reach of the actual jets.
        let pixel = g.metres_per_pixel();
        let size = strength.max(6. * pixel);
        if pulse.age < 0.23 && !g.settings.reduced_flashes {
            let scale = g.scale();
            let p = at * scale;
            let floor = vec3(p.x, terrain::surface(g, p) + pulse.lift * scale, p.y);
            let tint = [vec3(1.25, 4.5, 7.), vec3(7., 2.7, 0.45)][pulse.team];
            // A weaker departure still needs to clear the opaque counter.
            let glow = strength.max(8. * pixel);
            let power = (1. - pulse.age / 0.23).powi(2) * strength;
            air.spill(
                floor + Vec3::Y * 0.83 * scale * glow,
                5.8 * scale * glow,
                tint,
                0.58 * power,
            );
            air.flash(floor, 4.6 * scale * glow, tint, 0.63 * power);
        }
        pulse.wash(g, air, spread, size);
    }

    fn observe_jump(&mut self, g: &Game, u: &Unit, anchor: Vec2, dt: f32) {
        let remaining = u.close.flight_ticks;
        let flying = remaining > 0;
        if flying != (self.flight_ticks > 0) {
            // Both ends need consecutive sightings and a countdown that
            // could have reached the transition in the observed tick gap.
            let elapsed = g.state().tick.saturating_sub(self.tick);
            let (at, required) = if flying {
                (
                    self.anchor,
                    isle_rules::JUMP_TICKS.saturating_sub(remaining).max(1),
                )
            } else {
                (anchor, self.flight_ticks)
            };
            self.pulse = (!self.inside
                && self.kind == u.kind
                && (required..=HZ / 4).contains(&elapsed)
                && g.map().ground(at.into()))
            .then(|| JumpPulse {
                takeoff: flying,
                at,
                lift: vehicle_lift(g, at),
                age: 0.,
                team: u.team,
                phase: (u.id % 127) as f32 * 1.73,
            });
        } else if let Some(pulse) = &mut self.pulse {
            pulse.age += if pulse.takeoff { dt / 0.72 } else { dt };
            if pulse.age >= 1. {
                self.pulse = None;
            }
        }
        self.flight_ticks = remaining;
    }

    fn advance(&mut self, g: &Game, u: &Unit, anchor: Vec2, dt: f32) {
        let map = g.map();
        let data = &catalog().units[u.kind];
        if data.jump_pack() {
            self.observe_jump(g, u, anchor, dt);
            if models::Kind::JumpSquad.uses_icon(g.metres_per_pixel()) {
                // Only the jump needs a sighting beyond model range.
                self.members.clear();
                self.parts.clear();
                self.anchor = anchor;
                self.heading = u.heading;
                self.inside = false;
                return;
            }
        }
        let count = u.soldier_count();
        let hulls = Hulls::near(g.state(), anchor);
        let exit = self
            .inside
            .then(|| exit_point(map, self.anchor, anchor))
            .filter(|p| !position_jump(u, anchor - *p));
        if self.inside {
            self.anchor = anchor;
            self.heading = u.heading;
        }
        let delta = anchor - self.anchor;
        let replay = g.history.cursor.is_some();
        let moving = if replay {
            g.history.travel(u.id).unwrap_or_default()
        } else {
            delta
        };
        let walking = moving.length_squared() > 0.0001;
        let approach = approach(g, u, anchor);
        let deployed = !walking && approach.is_none() && infantry::deploys_at_rest(data);
        let direction = if walking {
            moving.to_angle()
        } else if deployed {
            // Traverse the gun in place instead of wheeling the whole crew.
            self.heading
        } else {
            u.heading
        };
        if replay {
            self.age = g.history.seconds();
            self.march = f32::from(walking);
            self.heading = direction;
        } else if dt > 0. {
            self.age += dt;
            let response = if walking { 4. } else { 1.4 };
            self.march += (f32::from(walking) - self.march) * (1. - (-response * dt).exp());
            let turn = (direction - self.heading + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
            self.heading += turn * (1. - (-6. * dt).exp());
        }
        if self.inside {
            self.age = 0.;
        }
        let forward = Vec2::from_angle(self.heading);
        self.members.truncate(count);
        for i in 0..count {
            let phase = ((u.id % 127) as f32 * 1.73 + i as f32 * 2.4).rem_euclid(TAU);
            // Give a deployed crew one fixed destination per member. Idle
            // half steps would otherwise fold the tripod during a reload.
            let (age, march) = if deployed {
                (0., 0.)
            } else {
                (self.age, self.march)
            };
            let local = formation(i, count, phase, age, march);
            let offset = forward.rotate(local);
            let taken = &self.members[..i];
            let shelter = u
                .shelter
                .get(i)
                .filter(|_| approach.is_none() && u.close.flight_ticks == 0);
            let duck = f32::from(shelter.is_some_and(|man| man.low));
            let slot = if let Some(man) = shelter {
                Some(Vec2::from(man.pos))
            } else if march > 0.5 && approach.is_none() && i < self.members.len() {
                self.members[i].march_slot(map, &hulls, anchor, forward, local, taken)
            } else {
                None
            }
            .unwrap_or_else(|| free_slot(map, &hulls, anchor, offset, taken));
            let mut goal = slot;
            let mut boarded = false;
            if let Some(a) = &approach {
                let gather = file_progress(a.progress, i, count);
                let file = goal.lerp(a.door, gather);
                if map.segment_open(anchor.into(), file.into()) {
                    goal = file;
                    // Keep the last soldier outside until the squad actually
                    // enters. A capture can stall or the player can cancel.
                    boarded = i + 1 < count && gather >= 1.;
                }
            }
            if i == self.members.len() {
                let pos = exit.unwrap_or(goal);
                let pose = if replay {
                    motion::Pose::replay(g, u, pos)
                } else {
                    motion::Pose::at(u, pos)
                };
                self.members.push(Soldier {
                    pos,
                    slot,
                    pose,
                    phase,
                    settled: f32::from(!walking && !self.inside),
                    duck,
                    show: true,
                    turn: None,
                });
            }
            let member = &mut self.members[i];
            member.slot = slot;
            member.duck += (duck - member.duck) * (1. - (-16. * dt).exp());
            member.show = self.age >= i as f32 * 0.095 || (!self.inside && member.show);
            if u.close.flight_ticks > 0 {
                member.show = true;
                member.pos = anchor + offset;
                member.turn = None;
                member.pose.advance(u, member.pos, dt);
            } else if dt > 0. && member.show {
                let target = member.waypoint(map, goal, anchor, self.anchor);
                let target = hulls.pass(map, member.pos, target);
                let gap = member.pos.distance(target);
                // The tail can jog to catch up after a turn. Keep the group
                // together even when the player speeds up the simulation.
                let pace = if shelter.is_some() {
                    // The anchor can be motionless while the file sprints
                    // for cover. Follow its updates at infantry speed.
                    data.field_mps().max(5.) + (gap * 1.65).min(4.)
                } else {
                    delta.length() / dt + (1.5 + gap * 1.65).min(5.8)
                };
                member.pos = member.pos.move_towards(target, pace * dt);
                member.pose.advance(u, member.pos, dt);
            }
            if boarded && member.pos.distance(goal) < 0.55 {
                member.show = false;
            }
            let moving = member.pose.travel().0.abs() > 0.08 || u.close.flight_ticks > 0;
            member.settled = if moving {
                (member.settled - dt * 5.3).max(0.)
            } else {
                (member.settled + dt * (2.21 + 0.29 * phase.sin())).min(1.)
            };
        }
        self.anchor = anchor;
        self.inside = false;
    }

    pub(super) fn figures<'a>(
        &'a mut self,
        painter: &'a Painter<'_>,
        art: &'a Art,
        u: &'a Unit,
        kind: usize,
    ) -> impl Iterator<Item = infantry::Figure> + 'a {
        let scale = painter.g.scale();
        let k = scale * models::Kind::Squad.metres();
        let action = art.infantry.performance(painter.g, u, |index| {
            self.members.get(index).is_some_and(|m| m.show)
        });
        let parts = &mut self.parts;
        parts.clear();
        let landing = self.pulse.filter(|p| !p.takeoff);
        self.members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.show)
            .flat_map(move |(i, m)| {
                let rig = if i == 0 {
                    &art.rigs[kind]
                } else if catalog().units[u.kind].jump_pack() {
                    &art.jumpers[u.team]
                } else {
                    &art.riflemen[u.team]
                };
                let pos = m.pos * scale;
                let ground =
                    painter.ground(pos) + Vec3::Y * (elevation(painter.g, u, m.pos) * scale);
                let body = Transform::from_translation(ground)
                    .with_rotation(painter.ground_rotation(pos, k, u.heading))
                    .with_scale(Vec3::splat(k));
                art.infantry.figures(
                    u,
                    &action,
                    infantry::Member {
                        pose: &m.pose,
                        phase: m.phase,
                        body,
                        rig,
                        index: i,
                        settled: m.settled,
                        duck: m.duck,
                        landing: landing.map_or(0., |l| l.compression(m.phase)),
                    },
                )
            })
            .inspect(move |&(part, pose, _, body)| {
                if u.close.flight_ticks == 0 && art.infantry.solid(part) {
                    parts.push((part, pose, body));
                }
            })
    }
}

// Staggered files on the move, dispersed security halt at rest. Stable
// individual offsets and phases keep a change in pace from reshuffling IDs.
fn formation(i: usize, count: usize, phase: f32, age: f32, march: f32) -> Vec2 {
    if count == 1 {
        return Vec2::ZERO;
    }
    let side = if i.is_multiple_of(2) { -1. } else { 1. };
    let rank = (count - 1) as f32 * 0.5 - i as f32;
    let file = vec2(rank * 0.91, side * (0.95 + 0.24 * phase.cos()));
    // Keep each file on its side of the leader when it fans out. Small
    // occasional half steps leave the feet planted between adjustments.
    let shift = ((age * 0.55 + phase).sin() * 5.).tanh();
    let width = if i / 2 % 2 == 1 { 2.75 } else { 1.02 };
    let spread = vec2(
        rank * 0.74 + 0.29 * phase.cos() + 0.24 * shift,
        side * (width + 0.31 * phase.sin() + 0.14 * shift),
    );
    spread.lerp(file, march)
}

fn free_slot(
    map: &maps::Map,
    hulls: &Hulls,
    anchor: Vec2,
    offset: Vec2,
    taken: &[Soldier],
) -> Vec2 {
    let free = |v: Vec2| {
        let p = hulls.outside(anchor + v, Vec2::X);
        (taken.iter().all(|q| q.slot.distance_squared(p) > 1.1)
            && map.segment_open(anchor.into(), p.into()))
        .then_some(p)
    };
    if let Some(p) = free(offset) {
        return p;
    }
    for r in [1.55, 2.8, 4.] {
        for turn in [0., 1., -1., 2., -2., 3., -3., 4.] {
            let v = Vec2::from_angle(offset.to_angle() + turn * TAU / 8.) * r;
            if let Some(p) = free(v) {
                return p;
            }
        }
    }
    hulls.outside(anchor, Vec2::X)
}

impl Soldier {
    // Look a couple of strides ahead of this file. A trunk between a
    // soldier and the squad centre is fine if their own lane stays clear.
    fn march_slot(
        &self,
        map: &maps::Map,
        hulls: &Hulls,
        anchor: Vec2,
        forward: Vec2,
        local: Vec2,
        taken: &[Soldier],
    ) -> Option<Vec2> {
        let slot = anchor + forward.rotate(local);
        let side = forward.perp() * local.y.signum();
        for step in [0., 0.8, 1.6, 2.4] {
            let p = hulls.outside(slot + side * step, side);
            if taken.iter().all(|q| q.slot.distance_squared(p) > 1.1)
                && map.segment_open(self.pos.into(), p.into())
                && map.segment_open(p.into(), (p + forward * 1.8).into())
            {
                return Some(p);
            }
        }
        None
    }

    fn waypoint(&mut self, map: &maps::Map, goal: Vec2, anchor: Vec2, old: Vec2) -> Vec2 {
        let open = |p: Vec2| map.segment_open(self.pos.into(), p.into());
        if open(goal) {
            self.turn = None;
            return goal;
        }
        if let Some(p) = self.turn
            && self.pos.distance_squared(p) > 0.01
            && open(p)
        {
            return p;
        }
        // Try following the squad around the corner before asking the
        // navigator for an independent detour. Never cut across a trunk.
        // A stationary anchor provides no trail. Following it again would
        // pin a soldier in place while their shelter is around the corner.
        self.turn = [anchor, old]
            .into_iter()
            .find(|&p| old != anchor && self.pos.distance_squared(p) > 0.01 && open(p))
            .or_else(|| {
                map.route(self.pos.into(), goal.into(), false)
                    .first()
                    .copied()
                    .map(Vec2::from)
            });
        self.turn.unwrap_or(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> (Game, Unit) {
        let mut g = Game {
            room: Room::Practice,
            ..default()
        };
        g.view.connected = true;
        g.view.state.phase = Phase::Playing;
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap();
        let u = Unit {
            kind,
            id: 7,
            hp: catalog().units[kind].hp,
            ..default()
        };
        (g, u)
    }

    fn tick<'a>(squads: &'a mut Squads, g: &Game, u: &Unit, p: Vec2) -> &'a Squad {
        let dt = squads.begin(g, 1. / 30.);
        squads.update(g, u, p, dt)
    }

    fn jump_scene(width: f32) -> (Game, Unit, Vec2) {
        let (mut g, mut u) = scene();
        g.size = vec2(1280., 810.);
        g.zoom = g.zoom_for_width(width);
        u.kind = catalog().units.iter().position(|d| d.jump_pack()).unwrap();
        u.hp = catalog().units[u.kind].hp;
        let p = vec2(-2193.5, 0.);
        g.focus_point(p.into());
        (g, u, p)
    }

    fn approaching_ground() -> (Game, Unit, Vec2, Squads) {
        let (mut g, mut u, p) = jump_scene(60.);
        let mut groups = Squads::default();
        u.close.flight_ticks = 2;
        assert!(tick(&mut groups, &g, &u, p - Vec2::X * 3.).pulse.is_none());
        g.view.state.tick += 2;
        u.close.flight_ticks = 0;
        (g, u, p, groups)
    }

    #[test]
    fn jump_takeoff_stays_at_the_last_visible_boots() {
        let (mut g, mut u, p) = jump_scene(120.);
        let mut groups = Squads::default();
        tick(&mut groups, &g, &u, p);
        g.view.state.tick += 3;
        u.close.flight_ticks = isle_rules::JUMP_TICKS - 2;
        let mut air = atmosphere::Air::default();
        let mut tracks = terrain::trampling::Tracks::default();
        air.begin(&g, 0.);
        let flying = p + Vec2::X * 4.;
        tick(&mut groups, &g, &u, flying).jump_wash(&g, &mut air, Some(&mut tracks));
        assert!(tracks.pressure_at(p) > 0.);
        assert_eq!(tracks.pressure_at(flying), 0.);
        assert!(air.effect_counts().0 > 0);
        g.paused = true;
        assert_eq!(tick(&mut groups, &g, &u, flying).pulse.unwrap().age, 0.);
        g.paused = false;
        for _ in 0..22 {
            g.view.state.tick += 2;
            u.close.flight_ticks -= 2;
            tick(&mut groups, &g, &u, flying);
        }
        assert!(tick(&mut groups, &g, &u, flying).pulse.is_none());
    }

    #[test]
    fn jump_icons_keep_both_ground_pulses_without_animating_hidden_figures() {
        let (mut g, mut u, p) = jump_scene(480.);
        assert!(role(&u).uses_icon(g.metres_per_pixel()));
        let mut groups = Squads::default();
        let mut air = atmosphere::Air::default();
        g.settings.reduced_flashes = false;
        g.settings.quality = settings::Quality::High;
        tick(&mut groups, &g, &u, p);
        for remaining in (0..=isle_rules::JUMP_TICKS).rev().step_by(3) {
            g.view.state.tick += 3;
            u.close.flight_ticks = remaining;
            let at = p + Vec2::X * (isle_rules::JUMP_TICKS - remaining) as f32 * 0.5;
            let squad = tick(&mut groups, &g, &u, at);
            assert!(squad.members.is_empty());
            if remaining == 0 || remaining == isle_rules::JUMP_TICKS {
                let pulse = squad.pulse.unwrap();
                assert_eq!(pulse.takeoff, remaining > 0);
                assert_eq!(pulse.at, at);
                air.begin(&g, 0.);
                squad.jump_wash(&g, &mut air, None);
                assert_eq!(air.effect_counts(), (14, 1, 1));
                g.settings.quality = settings::Quality::Low;
                air.begin(&g, 0.);
                squad.jump_wash(&g, &mut air, None);
                assert_eq!(air.effect_counts(), (6, 0, 0));
                g.settings.quality = settings::Quality::High;
            }
        }
    }

    #[test]
    fn jump_keeps_the_same_pulse_across_the_model_icon_boundary() {
        let (mut g, mut u, p) = jump_scene(120.);
        let mut groups = Squads::default();
        tick(&mut groups, &g, &u, p);
        for remaining in (0..=isle_rules::JUMP_TICKS).rev().step_by(3) {
            g.view.state.tick += 3;
            u.close.flight_ticks = remaining;
            let at = p + Vec2::X * (isle_rules::JUMP_TICKS - remaining) as f32 * 0.5;
            let icon = remaining < isle_rules::JUMP_TICKS;
            g.zoom = g.zoom_for_width(if icon { 480. } else { 120. });
            let squad = tick(&mut groups, &g, &u, at);
            assert_eq!(squad.members.is_empty(), icon);
            if remaining == isle_rules::JUMP_TICKS - 3 {
                let pulse = squad.pulse.unwrap();
                assert!(pulse.takeoff && pulse.age > 0.);
                assert_eq!(pulse.at, p);
            }
        }
        let landing = groups.current[&u.id].pulse.unwrap();
        assert!(!landing.takeoff && landing.age == 0.);
        g.zoom = g.zoom_for_width(120.);
        g.view.state.tick += 3;
        let squad = tick(&mut groups, &g, &u, landing.at);
        assert!(!squad.members.is_empty());
        assert!(squad.pulse.unwrap().age > landing.age);
    }

    #[test]
    fn jump_takeoff_requires_a_recent_ground_sighting_and_a_fresh_countdown() {
        let (mut g, mut u, p) = jump_scene(480.);
        for (gap, remaining, hidden) in [
            (3, isle_rules::JUMP_TICKS / 2, false),
            (HZ, isle_rules::JUMP_TICKS, false),
            (3, isle_rules::JUMP_TICKS, true),
        ] {
            let mut groups = Squads::default();
            u.close.flight_ticks = 0;
            tick(&mut groups, &g, &u, p);
            if hidden {
                groups.begin(&g, 0.03);
            }
            g.view.state.tick += gap;
            u.close.flight_ticks = remaining;
            assert!(tick(&mut groups, &g, &u, p).pulse.is_none());
        }
    }

    #[test]
    fn jump_touchdown_compresses_grass_where_the_squad_landed() {
        let (mut g, u, p, mut groups) = approaching_ground();
        g.settings.reduced_flashes = true;
        let pressure = |groups: &mut Squads, g: &Game, at| {
            let squad = tick(groups, g, &u, at);
            let mut tracks = terrain::trampling::Tracks::default();
            let mut air = atmosphere::Air::default();
            air.begin(g, 0.);
            squad.jump_wash(g, &mut air, Some(&mut tracks));
            [p, p + Vec2::Y * 2.4, at].map(|pos| tracks.pressure_at(pos))
        };
        let first = pressure(&mut groups, &g, p);
        assert!(first[0] > 0.5);
        assert_eq!(first[1], 0.);
        let moved = p + Vec2::X * 6.;
        for _ in 0..5 {
            tick(&mut groups, &g, &u, moved);
        }
        let spread = pressure(&mut groups, &g, moved);
        assert!(spread[1] > 0.2 && spread[0] < first[0]);
        assert_eq!(spread[2], 0.);
        g.paused = true;
        assert_eq!(pressure(&mut groups, &g, moved), spread);
        g.paused = false;
        for _ in 0..30 {
            tick(&mut groups, &g, &u, moved);
        }
        assert_eq!(pressure(&mut groups, &g, moved), [0.; 3]);
    }

    #[test]
    fn jump_touchdown_lights_fade_before_the_dust_and_respect_reduced_flashes() {
        let (mut g, u, p, mut groups) = approaching_ground();
        let mut air = atmosphere::Air::default();
        let mut effects = |g: &Game, groups: &mut Squads| {
            air.begin(g, 0.);
            tick(groups, g, &u, p).jump_wash(g, &mut air, None);
            air.effect_counts()
        };
        g.settings.reduced_flashes = false;
        g.settings.quality = settings::Quality::High;
        let (dust, flash, spill) = effects(&g, &mut groups);
        assert!(dust > 0);
        assert_eq!((flash, spill), (1, 1));
        g.settings.reduced_flashes = true;
        assert_eq!(effects(&g, &mut groups), (dust, 0, 0));
        g.settings.reduced_flashes = false;
        for _ in 0..8 {
            tick(&mut groups, &g, &u, p);
        }
        assert_eq!(effects(&g, &mut groups), (dust, 0, 0));
        for _ in 0..18 {
            tick(&mut groups, &g, &u, p);
        }
        assert_eq!(effects(&g, &mut groups), (0, 0, 0));
    }

    #[test]
    fn jump_touchdown_requires_an_uninterrupted_visible_descent() {
        let (mut g, u, p, mut groups) = approaching_ground();
        assert!(tick(&mut Squads::default(), &g, &u, p).pulse.is_none());
        groups.begin(&g, 0.03);
        assert!(tick(&mut groups, &g, &u, p).pulse.is_none());
        let (_, _, _, mut groups) = approaching_ground();
        assert!(tick(&mut groups, &g, &u, p + Vec2::X * 50.).pulse.is_none());
        let (_, _, _, mut groups) = approaching_ground();
        g.view.state.tick += HZ;
        assert!(tick(&mut groups, &g, &u, p).pulse.is_none());
        let (mut g, _, _, mut groups) = approaching_ground();
        g.history.cursor = Some(0);
        groups.begin(&g, 0.03);
        g.history.cursor = None;
        assert!(tick(&mut groups, &g, &u, p).pulse.is_none());
    }

    #[test]
    fn a_witnessed_loss_topples_only_last_frame_soldiers_then_releases_them() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
        let (mut g, mut u) = scene();
        g.zoom = g.zoom_for_width(160.);
        u.pos = [-2193.5, 0.];
        g.focus_point(u.pos);
        let event = CombatEvent {
            tick: 0,
            id: 31,
            source: None,
            impact: Some(Impact {
                outcome: Outcome::Destroyed,
                unit: Some(CombatUnit::from(&u)),
                pos: u.pos,
            }),
        };
        let mut groups = Squads::default();
        let feet = Transform::from_xyz(1., 0., 2.).with_scale(Vec3::splat(g.scale()));
        let head = feet * Transform::from_xyz(0., 1.7, 0.);
        let observe = |groups: &mut Squads| {
            tick(groups, &g, &u, u.pos.into());
            groups.current.get_mut(&u.id).unwrap().parts = vec![(1, feet, true), (2, head, false)];
        };
        observe(&mut groups);
        g.feedback.playback(&[event], 0., true);
        let draw = |groups: &mut Squads, g: &Game| {
            groups.begin(g, 0.03);
            let mut poses = vec![];
            groups.fallen(g, 3, |mesh, pose, _| poses.push((mesh, pose)));
            poses
        };
        assert!(draw(&mut groups, &g).contains(&(2, head)));
        g.feedback.active[0].age = 0.55;
        let fell = draw(&mut groups, &g);
        assert!(fell.iter().any(|(part, _)| *part == 3));
        assert!(
            fell.iter()
                .any(|(part, p)| *part == 2 && p.translation.y < head.translation.y * 0.5)
        );
        assert_eq!(draw(&mut groups, &g), fell);
        g.feedback.active[0].age = 0.9;
        assert!(draw(&mut groups, &g).is_empty());
        assert!(groups.current.is_empty());
        // A frame without sight before a delayed report cannot revive the kit.
        g.feedback.active[0].age = 0.1;
        tick(&mut groups, &g, &u, u.pos.into());
        groups.current.get_mut(&u.id).unwrap().parts = vec![(1, feet, true)];
        groups.begin(&g, 0.03);
        assert!(draw(&mut groups, &g).is_empty());
    }

    #[test]
    fn deployed_crews_hold_their_ground_between_salvos() {
        let (g, mut u) = scene();
        let p = vec2(-2193.5, 0.);
        for id in [
            "sdf_hwt_heavy_bolter",
            "sdf_mortar_team",
            "vanguard_plasma_mortar",
            "vanguard_heavy_support_laser",
            "vanguard_recon_sniper",
        ] {
            u.kind = catalog().units.iter().position(|d| d.id == id).unwrap();
            u.hp = catalog().units[u.kind].hp;
            let mut groups = Squads::default();
            let positions = tick(&mut groups, &g, &u, p)
                .members
                .iter()
                .map(|m| m.pos)
                .collect::<Vec<_>>();
            for _ in 0..240 {
                let squad = tick(&mut groups, &g, &u, p);
                for (m, start) in squad.members.iter().zip(&positions) {
                    assert_eq!(m.pos, *start, "{id} shifted while deployed");
                    assert_eq!(m.settled, 1., "{id} folded up at rest");
                }
            }
            for step in 1..=45 {
                tick(&mut groups, &g, &u, p + Vec2::X * (0.08 * step as f32));
            }
            let moved = tick(&mut groups, &g, &u, p + Vec2::X * 3.6);
            assert!(moved.members[0].pos.x > positions[0].x + 1., "{id}");
        }
    }

    #[test]
    fn individuals_round_a_black_isle_obstacle_and_regroup_without_crossing_it() {
        let (g, u) = scene();
        let map = g.map();
        let mut groups = Squads::default();
        let mut p = vec2(-864.44, -800.);
        let target = vec2(-735.56, -800.);
        assert!(!map.segment_open(p.into(), target.into()));
        let route = map.route(p.into(), target.into(), false);
        assert!(route.len() > 1);
        let sample = |s: &Squad| s.members.iter().map(|m| m.pos).collect::<Vec<_>>();
        let mut prev = sample(tick(&mut groups, &g, &u, p));
        assert_eq!(prev.len(), 8);
        let mut split = false;
        for dest in route.into_iter().map(Vec2::from) {
            while p != dest {
                p = p.move_towards(dest, 0.126);
                let next = sample(tick(&mut groups, &g, &u, p));
                for (&a, &b) in prev.iter().zip(&next) {
                    assert!(map.segment_open(a.into(), b.into()), "{a} → {b}");
                    assert!(b.distance(p) < 8., "lagged behind at {b} vs {p}");
                }
                split |= next
                    .iter()
                    .zip(&prev)
                    .any(|(a, b)| ((*a - *b) - (next[0] - prev[0])).length() > 0.04);
                prev = next;
            }
        }
        assert!(split);
        for _ in 0..100 {
            tick(&mut groups, &g, &u, p);
        }
        let rest = sample(tick(&mut groups, &g, &u, p));
        for (i, a) in rest.iter().enumerate() {
            assert!(a.distance(target) < 4.1);
            assert!(rest[..i].iter().all(|b| a.distance(*b) > 0.94));
        }
    }

    #[test]
    fn marching_files_can_pass_on_opposite_sides_of_a_lone_tree() {
        let (g, u) = scene();
        let mut groups = Squads::default();
        let tree = vec2(-4083.394, 212.66182);
        let mut p = tree + vec2(-10., 0.6);
        let goal = tree + Vec2::X * 10.;
        let map = g.map();
        let path = map.route(p.into(), goal.into(), false);
        let mut crossings = [0, 0];
        let mut previous = tick(&mut groups, &g, &u, p)
            .members
            .iter()
            .map(|m| m.pos)
            .collect::<Vec<_>>();
        for dest in path.into_iter().map(Vec2::from) {
            while p != dest {
                p = p.move_towards(dest, 4. / 30.);
                let squad = tick(&mut groups, &g, &u, p);
                for (a, m) in previous.iter_mut().zip(&squad.members) {
                    assert!(map.segment_open((*a).into(), m.pos.into()));
                    if a.x < tree.x && m.pos.x >= tree.x {
                        crossings[usize::from(m.pos.y > tree.y)] += 1;
                    }
                    *a = m.pos;
                }
            }
        }
        assert!(crossings.into_iter().all(|n| n > 0), "{crossings:?}");
        assert!(previous.iter().all(|q| q.distance(goal) < 4.5));
    }

    #[test]
    fn a_stationary_anchor_does_not_pin_a_soldier_behind_an_obstacle() {
        let (g, mut u) = scene();
        let start = vec2(-864.44, -800.);
        let end = vec2(-735.56, -800.);
        assert!(!g.map().segment_open(start.into(), end.into()));
        let mut squad = Squad::default();
        u.shelter.push(isle_rules::SoldierPose {
            pos: start.into(),
            ..default()
        });
        squad.advance(&g, &u, start, 1. / 30.);
        let member = &mut squad.members[0];
        let next = member.waypoint(g.map(), end, start, start);
        assert_ne!(next, start);
        assert!(g.map().segment_open(start.into(), next.into()));
    }

    #[test]
    fn a_soldier_follows_his_own_shelter_and_regroups_after_leaving_it() {
        use isle_rules::{CoverKind, SoldierPose};
        let (g, mut u) = scene();
        let anchor = vec2(-2100., 0.);
        u.pos = anchor.into();
        u.morale = 100.;
        let mut groups = Squads::default();
        let n = tick(&mut groups, &g, &u, anchor).members.len();
        u.shelter = (0..n)
            .map(|i| SoldierPose {
                pos: (anchor + vec2(i as f32 * 1.4 - 5., 4.)).into(),
                cover: Some(CoverKind::Wall),
                low: true,
            })
            .collect();
        let mut last = groups.current[&u.id].members[0].pos;
        for _ in 0..100 {
            let squad = tick(&mut groups, &g, &u, anchor);
            let next = squad.members[0].pos;
            assert!(last.distance(next) < 0.5);
            last = next;
        }
        let squad = tick(&mut groups, &g, &u, anchor);
        for (member, destination) in squad.members.iter().zip(&u.shelter) {
            assert_eq!(member.pos, Vec2::from(destination.pos));
            assert!(member.duck > 0.99);
        }
        let first = squad.members[0].pos;
        u.shelter.clear();
        let next = tick(&mut groups, &g, &u, anchor).members[0].pos;
        assert!(first.distance(next) < 0.4);
        for _ in 0..100 {
            tick(&mut groups, &g, &u, anchor);
        }
        assert!(
            groups.current[&u.id]
                .members
                .iter()
                .all(|m| m.pos.distance(anchor) < 4.5 && m.duck < 0.01)
        );
    }

    #[test]
    fn files_pass_the_wreck_on_foot_without_crossing_the_hull() {
        let (mut g, mut u) = scene();
        let centre = vec2(-2100., 0.);
        let wreck = isle_rules::Wreck {
            id: 8,
            kind: catalog()
                .units
                .iter()
                .position(|d| d.id == "sdf_bastion_mbt")
                .unwrap(),
            pos: centre.into(),
            ..default()
        };
        g.view.state.wrecks.push(wreck);
        let mut groups = Squads::default();
        let mut previous: Vec<Vec2> = vec![];
        for frame in 0..420 {
            let p = centre + Vec2::X * ((frame as f32 * 0.13).min(40.) - 20.);
            u.pos = p.into();
            let squad = tick(&mut groups, &g, &u, p);
            for (member, &start) in squad.members.iter().zip(&previous) {
                let delta: Vec2 = member.pos - start;
                let t =
                    ((centre - start).dot(delta) / delta.length_squared().max(1e-6)).clamp(0., 1.);
                assert!((start + delta * t).distance(centre) >= wreck.radius());
                assert!(g.map().segment_open(start.into(), member.pos.into()));
            }
            previous = squad.members.iter().map(|m| m.pos).collect();
        }
        assert!(previous.iter().all(|p| p.distance(u.pos.into()) < 4.5));
    }

    #[test]
    fn dismounts_file_out_before_spreading_and_hidden_squads_leave_no_trail() {
        let (mut g, mut u) = scene();
        let mut groups = Squads::default();
        u.pos = [-2200., 0.];
        u.mounted = Some(3);
        groups.begin(&g, 1. / 30.);
        groups.inside(&u);
        u.mounted = None;
        let p = vec2(-2193.5, 0.);
        let first = tick(&mut groups, &g, &u, p);
        assert_eq!(first.members.iter().filter(|m| m.show).count(), 1);
        assert!(first.members[0].pos.distance(p) > 2.);
        let mut last = 0;
        for _ in 0..90 {
            let s = tick(&mut groups, &g, &u, p);
            let n = s.members.iter().filter(|m| m.show).count();
            assert!((last..=last + 1).contains(&n));
            last = n;
        }
        assert_eq!(last, 8);
        g.paused = true;
        let snapshot = |s: &Squad| {
            s.members
                .iter()
                .map(|m| (m.pos, m.pose.travel(), s.age))
                .collect::<Vec<_>>()
        };
        let before = snapshot(tick(&mut groups, &g, &u, p));
        assert_eq!(before, snapshot(tick(&mut groups, &g, &u, p)));
        g.paused = false;
        groups.begin(&g, 1. / 30.);
        u.hp *= 0.5;
        let fresh = tick(&mut groups, &g, &u, p + Vec2::X * 18.);
        assert_eq!(fresh.members.len(), 4);
        assert!(fresh.members.iter().all(|m| m.pos.x > p.x + 12.));
    }

    #[test]
    fn a_garrison_uses_the_door_and_keeps_a_rearguard_until_entry_completes() {
        let (mut g, mut u) = scene();
        let mut groups = Squads::default();
        let map = g.map();
        let id = map.structure_at([-800., -800.]).unwrap();
        let (centre, _, _) = map.roof(id).unwrap();
        let door = Vec2::from(map.nearby_ground(centre).unwrap());
        g.view.state.buildings.resize(map.site_count(), 100.);
        u.orders.push(Command::Garrison(id));
        let frames = catalog().units[u.kind].entry_ticks() / 2;
        let mut partial = false;
        for frame in 0..frames {
            u.elapsed = frame * 2;
            let s = tick(&mut groups, &g, &u, door);
            let outside = s.members.iter().filter(|m| m.show).count();
            assert!(outside > 0, "empty site before capture at frame {frame}");
            partial |= outside < 8;
        }
        assert!(partial);
        u.pos = centre;
        u.building = Some(id);
        groups.begin(&g, 1. / 30.);
        groups.inside(&u);
        u.building = None;
        u.orders.clear();
        let first = tick(&mut groups, &g, &u, door);
        assert_eq!(first.members.iter().filter(|m| m.show).count(), 1);
        assert!(first.members[0].pos.distance(door) < 0.6);
    }
}
