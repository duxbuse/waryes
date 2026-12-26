//! Fixed-wing steering and automatic defensive flight.
use super::*;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::battle) enum MissileWarning {
    Plane { heading: f32, origin: Point },
    Helicopter { direction: Vec2 },
}

impl MissileWarning {
    pub(in crate::battle) fn at_launch(
        target: &Unit,
        origin: Point,
        size: f32,
        ticks: u32,
    ) -> Option<Self> {
        if !target.airborne() {
            return None;
        }
        if target.plane() {
            return Some(Self::Plane {
                heading: target.heading,
                origin,
            });
        }
        // Keep the same side throughout this missile's flight. Reverse any
        // lateral motion that the launcher used to lead the helicopter.
        let pos = Vec2::from(target.pos);
        let approach = (pos - Vec2::from(origin))
            .try_normalize()
            .unwrap_or_else(|| Vec2::from_angle(target.heading));
        let mut direction = approach.perp();
        if direction.dot(target.last_step.into()) > 0. {
            direction = -direction;
        }
        let reach = target.data().road_mps() * STEP * ticks as f32;
        let room = |dir: Vec2| (pos + dir * reach).abs().max_element() <= size * 0.5;
        if !room(direction) {
            direction = if room(-direction) {
                -direction
            } else {
                -pos.normalize_or_zero()
            };
        }
        Some(Self::Helicopter { direction })
    }
}

impl Unit {
    pub(super) fn fly(&mut self, size: f32, goal: Option<Point>, reverse: bool) {
        if self.flight_step(size, goal, reverse || goal.is_none(), None) {
            self.path.remove(0);
        }
    }

    /// Suspend navigation without consuming a waypoint or replacing orders.
    pub(super) fn evade(&mut self, size: f32, warning: MissileWarning) {
        match warning {
            MissileWarning::Plane { heading, origin } => {
                // Continue an existing bank or break away from the launcher.
                let bank = self.heading - heading;
                let threat = Vec2::from(origin) - Vec2::from(self.pos);
                let side = if bank.abs() > 0.001 {
                    bank.signum()
                } else if Vec2::from_angle(self.heading).perp_dot(threat) > 0. {
                    -1.
                } else {
                    1.
                };
                // Evacuating planes can still cross their home edge.
                if self.flight_step(size, None, false, Some(side)) {
                    self.path.clear();
                }
            }
            MissileWarning::Helicopter { direction } => {
                // An airborne command helicopter can climb and strafe at
                // once. A fully landed one never receives a warning.
                self.landing_ticks = self.landing_ticks.saturating_sub(1);
                if self.orders.is_empty() && !self.routing {
                    self.hover_station.get_or_insert(self.pos);
                }
                let edge = Vec2::splat(size * 0.5);
                let delta = direction * self.data().road_mps() * STEP;
                self.pos = (Vec2::from(self.pos) + delta).clamp(-edge, edge).into();
            }
        }
    }

    pub(super) fn resume_hover(&mut self) -> bool {
        let Some(station) = self.hover_station else {
            return false;
        };
        if !self.orders.is_empty() || self.routing || !self.airborne() {
            self.hover_station = None;
            return false;
        }
        self.pos = Vec2::from(self.pos)
            .move_towards(station.into(), self.data().road_mps() * STEP)
            .into();
        if self.pos == station {
            self.hover_station = None;
        }
        true
    }

    /// Fixed-wing weapons share a forward cone, measured either side of the nose.
    pub const PLANE_FIRE_HALF_ANGLE_DEG: f32 = 45.;

    pub fn in_firing_arc(&self, target: Point) -> bool {
        if !self.plane() {
            return true;
        }
        let offset = Vec2::from(target) - Vec2::from(self.pos);
        let forward = Vec2::from_angle(self.heading);
        let half_angle = Self::PLANE_FIRE_HALF_ANGLE_DEG.to_radians();
        forward.dot(offset) * half_angle.tan() > forward.perp_dot(offset).abs()
    }

    /// Once past the target, extend the run before banking. This leaves
    /// enough straight flight to acquire a lock on the next approach.
    pub(in crate::battle) fn attack_run(&mut self, size: f32, target: Point) {
        let pos = Vec2::from(self.pos);
        let offset = Vec2::from(target) - pos;
        let forward = Vec2::from_angle(self.heading);
        let run_out = self.data().road_mps(); // two seconds at half cruise
        let goal = if forward.dot(offset) <= 0. && offset.length() < run_out {
            (pos + forward * run_out).to_array()
        } else {
            target
        };
        // A pass must never consume a suspended move waypoint.
        self.flight_step(size, Some(goal), true, None);
    }

    fn flight_step(
        &mut self,
        size: f32,
        goal: Option<Point>,
        half_speed: bool,
        bank: Option<f32>,
    ) -> bool {
        let pos = Vec2::from(self.pos);
        let speed = self.data().road_mps();
        let rate = self.data().turn_rate(self.veterancy);
        let limit = rate * STEP;
        let radius = speed / rate;
        let step = speed * STEP * if half_speed { 0.5 } else { 1. };
        let edge = size * 0.5;
        let home = self.evacuating().then(|| sign(self.team));
        let offset = goal.map(|p| Vec2::from(p) - pos);
        let forward = Vec2::from_angle(self.heading);
        let mut turn = if let Some(side) = bank {
            side * limit
        } else if let Some(side) = home {
            // Any point on the home edge is an exit. Don't chase the old
            // departure latitude after turning around.
            (-forward.y * side).atan2(forward.x * side)
        } else if let Some(delta) = offset {
            // A point inside the turn circle cannot be reached by holding
            // that bank. Extend straight until there's room to come around.
            let lateral = forward.perp_dot(delta);
            // Each tick moves along the new heading, so the centre of
            // the discrete circle sits half a step behind the wing.
            let along = forward.dot(delta);
            if delta.length_squared() + step * along < step / (0.5 * limit).tan() * lateral.abs()
                || delta.length() <= step
            {
                0.
            } else {
                lateral.atan2(along)
            }
        } else {
            // Idle planes circle in twenty seconds at half speed.
            2. * PI * STEP / 20.
        };
        turn = turn.clamp(-limit, limit);

        // Leave room for a full-speed turn even if the next order ends a
        // half-speed orbit. Pick the side with more room at a corner.
        let clearance = |centre: Vec2| {
            let x = home.map_or(centre.x.abs(), |side| -side * centre.x);
            edge - x.max(centre.y.abs()) - radius
        };
        let normal = forward.perp() * radius;
        let left = clearance(pos - normal);
        let right = clearance(pos + normal);
        let avoiding = left.max(right) < 2. * speed * STEP && {
            let desired = Vec2::from_angle(self.heading + turn);
            let ahead = pos + desired * step;
            let side = desired.perp() * radius;
            clearance(ahead - side).max(clearance(ahead + side)) <= left.max(right)
        };
        if avoiding {
            turn = if left > right { -limit } else { limit };
        }

        self.heading += turn;
        let delta = Vec2::from_angle(self.heading) * step + Vec2::from(self.movement_residual);
        let next = pos + delta;
        self.movement_residual = (delta - (next - pos)).to_array();
        self.pos = next.to_array();
        if let Some(side) = home {
            return side * next.x >= edge;
        }
        offset.is_some_and(|offset| {
            offset.length() <= step
                || avoiding && offset.length() <= 2. * radius && forward.dot(offset) <= step
        })
    }
}
