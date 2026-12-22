//! Fixed-wing flight. Steering changes the nose first, then the plane
//! travels along that heading for the whole tick, even on arrival.
use super::*;
use glam::Vec2;

impl Unit {
    pub(super) fn fly(&mut self, size: f32, goal: Option<Point>, reverse: bool) {
        if self.flight_step(size, goal, reverse || goal.is_none()) {
            self.path.remove(0);
        }
    }

    /// Fixed-wing attacks use the forward 90° arc, including secondary guns.
    pub fn in_firing_arc(&self, target: Point) -> bool {
        if !self.plane() {
            return true;
        }
        let offset = Vec2::from(target) - Vec2::from(self.pos);
        let forward = Vec2::from_angle(self.heading);
        forward.dot(offset) > forward.perp_dot(offset).abs()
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
        // A pass must never consume a suspended attack-move waypoint.
        self.flight_step(size, Some(goal), true);
    }

    fn flight_step(&mut self, size: f32, goal: Option<Point>, half_speed: bool) -> bool {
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
        let mut turn = if let Some(side) = home {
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
