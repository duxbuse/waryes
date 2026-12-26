//! Local formation movement for close-range models. All distances here are
//! playable metres. The squad's command, targeting and fog anchor stays put.
use super::*;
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
}

struct Soldier {
    pos: Vec2,
    slot: Vec2,
    pose: motion::Pose,
    phase: f32,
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

    pub(super) fn update(&mut self, g: &Game, u: &Unit, anchor: Vec2, dt: f32) -> &Squad {
        let mut squad = self
            .previous
            .remove(&u.id)
            .filter(|s| s.inside || !position_jump(u, anchor - s.anchor))
            .unwrap_or_else(|| Squad {
                anchor,
                heading: u.heading,
                ..default()
            });
        squad.advance(g, u, anchor, dt);
        self.current.entry(u.id).or_insert(squad)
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
    fn advance(&mut self, g: &Game, u: &Unit, anchor: Vec2, dt: f32) {
        let map = g.map();
        let data = &catalog().units[u.kind];
        let n = data.model_count.max(1) as f32;
        let count = (u.hp / data.hp * n).ceil().clamp(1., n) as usize;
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
        let direction = if walking {
            moving.to_angle()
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
        let approach = approach(g, u, anchor);
        let forward = Vec2::from_angle(self.heading);
        self.members.truncate(count);
        for i in 0..count {
            let phase = ((u.id % 127) as f32 * 1.73 + i as f32 * 2.4).rem_euclid(TAU);
            let local = formation(i, count, phase, self.age, self.march);
            let offset = forward.rotate(local);
            let taken = &self.members[..i];
            let slot = if self.march > 0.5 && approach.is_none() && i < self.members.len() {
                self.members[i].march_slot(map, anchor, forward, local, taken)
            } else {
                None
            }
            .unwrap_or_else(|| free_slot(map, anchor, offset, taken));
            let mut goal = slot;
            let mut boarded = false;
            if let Some(a) = &approach {
                let rank = i as f32 / count as f32;
                let gather = ((a.progress - rank * 0.55) / 0.45).clamp(0., 1.);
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
                    show: true,
                    turn: None,
                });
            }
            let member = &mut self.members[i];
            member.slot = slot;
            member.show = self.age >= i as f32 * 0.095 || (!self.inside && member.show);
            if u.close.flight_ticks > 0 {
                member.show = true;
                member.pos = anchor + offset;
                member.turn = None;
                member.pose.advance(u, member.pos, dt);
            } else if dt > 0. && member.show {
                let target = member.waypoint(map, goal, anchor, self.anchor);
                let gap = member.pos.distance(target);
                // The tail can jog to catch up after a turn. Keep the group
                // together even when the player speeds up the simulation.
                let pace = delta.length() / dt + (1.5 + gap * 1.65).min(5.8);
                member.pos = member.pos.move_towards(target, pace * dt);
                member.pose.advance(u, member.pos, dt);
            }
            if boarded && member.pos.distance(goal) < 0.55 {
                member.show = false;
            }
        }
        self.anchor = anchor;
        self.inside = false;
    }

    pub(super) fn figures<'a>(
        &'a self,
        painter: &'a Painter<'_>,
        art: &'a Art,
        u: &'a Unit,
        kind: usize,
    ) -> impl Iterator<Item = (usize, Transform)> + 'a {
        let scale = painter.g.scale();
        let k = scale * models::Kind::Squad.metres();
        self.members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.show)
            .map(move |(i, m)| {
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
                let time = self.age;
                let watch = (time * 1.21 + m.phase).sin() * 0.24 + 0.35 * m.phase.cos();
                let crouch = ((time * 0.72 + m.phase).sin() * 3. - 2.).clamp(0., 1.) * 0.72;
                m.pose.infantry(u, body, rig, m.phase, watch, crouch)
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

fn free_slot(map: &maps::Map, anchor: Vec2, offset: Vec2, taken: &[Soldier]) -> Vec2 {
    let free = |v: Vec2| {
        let p = anchor + v;
        taken.iter().all(|q| q.slot.distance_squared(p) > 1.1)
            && map.segment_open(anchor.into(), p.into())
    };
    if free(offset) {
        return anchor + offset;
    }
    for r in [1.55, 2.8, 4.] {
        for turn in [0., 1., -1., 2., -2., 3., -3., 4.] {
            let v = Vec2::from_angle(offset.to_angle() + turn * TAU / 8.) * r;
            if free(v) {
                return anchor + v;
            }
        }
    }
    anchor
}

impl Soldier {
    // Look a couple of strides ahead of this file. A trunk between a
    // soldier and the squad centre is fine if their own lane stays clear.
    fn march_slot(
        &self,
        map: &maps::Map,
        anchor: Vec2,
        forward: Vec2,
        local: Vec2,
        taken: &[Soldier],
    ) -> Option<Vec2> {
        let slot = anchor + forward.rotate(local);
        let side = forward.perp() * local.y.signum();
        for step in [0., 0.8, 1.6, 2.4] {
            let p = slot + side * step;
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
        self.turn = [anchor, old].into_iter().find(|p| open(*p)).or_else(|| {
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
