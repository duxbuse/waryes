use super::*;

/// One unit moving across a clear, paved yard. Coordinates are metres
/// relative to the yard centre and headings are in radians from +X.
#[derive(Clone, Debug)]
pub struct DrivePreview {
    unit: Unit,
}

impl DrivePreview {
    pub fn new(kind: usize, veterancy: u32, pos: Point, heading: f32) -> Self {
        Self {
            unit: Unit {
                kind,
                veterancy,
                pos,
                heading,
                hp: catalog().units[kind].hp,
                ..Default::default()
            },
        }
    }

    pub fn unit(&self) -> &Unit {
        &self.unit
    }

    /// Restore momentum from a sampled pose before requesting a stop.
    /// Speed is nonnegative in m/s. Bearing is the direction of travel.
    pub fn with_motion(mut self, speed: f32, bearing: f32) -> Self {
        self.unit.drive_speed = speed;
        self.unit.drive_bearing = bearing;
        self.unit.braking = speed > 0.;
        self
    }

    /// Start one leg. An interrupted leg brakes before changing direction.
    pub fn drive_to(&mut self, dest: Point, reverse: bool, facing: Option<f32>) {
        self.stop();
        let u = &mut self.unit;
        u.path.push(dest);
        u.orders
            .push(if reverse { Reverse(dest) } else { Fast(dest) });
        if let Some(angle) = facing {
            u.orders.push(Face(Facing::Heading(angle)));
        }
    }

    /// Stay in forward gear through a waypoint. The driver chooses the
    /// speed it can carry into the next segment, just as on a routed move.
    pub fn drive_via(&mut self, waypoint: Point, dest: Point, facing: f32) {
        self.drive_to(dest, false, Some(facing));
        self.unit.path.insert(0, waypoint);
    }

    /// Cancel the manoeuvre, preserving momentum for the braking ticks.
    pub fn stop(&mut self) {
        let u = &mut self.unit;
        u.clear_route();
        u.braking = u.drive_speed > 0.;
    }

    /// Advance one battle tick. Returns true on the tick that finishes
    /// braking, parking and any requested turn.
    pub fn step(&mut self) -> bool {
        let u = &mut self.unit;
        let map = maps::driving_yard();
        let traffic = Traffic::default();
        u.advance_battery();
        if u.braking {
            u.brake(map, &traffic);
        } else if let Some(&order) = u.orders.first() {
            if let Face(facing) = order
                && !u.data().wheeled()
            {
                if !u.turn_to_face(facing) {
                    return false;
                }
            } else {
                if u.path.is_empty() {
                    u.path.push(u.pos);
                }
                u.drive(map, matches!(order, Reverse(_)), &traffic);
                if !u.path.is_empty() {
                    return false;
                }
            }
            u.orders.remove(0);
        }
        u.orders.is_empty() && !u.braking
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paved_preview_matches_the_battle_driver_tick_for_tick() {
        let map = maps::get(0);
        let kind = catalog()
            .units
            .iter()
            .position(|data| data.id == "sdf_behemoth")
            .unwrap();
        let start = [-440., 0.];
        let goal = [-40., 0.];
        let mut preview = DrivePreview::new(kind, 2, start, 0.);
        preview.drive_to(goal, false, None);
        let mut actual = Unit {
            kind,
            veterancy: 2,
            pos: start,
            path: vec![goal],
            orders: vec![Fast(goal)],
            ..Default::default()
        };
        for _ in 0..120 * HZ {
            actual.move_tick(map, false);
            let done = preview.step();
            assert_eq!(preview.unit().pos, actual.pos);
            assert_eq!(preview.unit().drive_speed, actual.drive_speed);
            assert_eq!(done, actual.path.is_empty());
            if done {
                assert_eq!(actual.pos, goal);
                return;
            }
        }
        panic!("preview never parked");
    }

    #[test]
    fn every_powered_driver_parks_on_the_requested_bearing_in_both_gears() {
        for (kind, data) in
            catalog().units.iter().enumerate().filter(|(_, d)| {
                d.tracked() || d.wheeled() || d.hovers() || d.id.contains("_walker")
            })
        {
            for reverse in [false, true] {
                let start = [385., -444.];
                let goal = [450., -425.];
                let facing = 1.7;
                let mut preview = DrivePreview::new(kind, 1, start, 0.7);
                assert_eq!(preview.unit().airborne(), data.helicopter);
                preview.drive_to(goal, reverse, Some(facing));
                let done = (0..60 * HZ).any(|_| preview.step());
                let u = preview.unit();
                let gap = (u.heading - facing + PI).rem_euclid(2. * PI) - PI;
                assert!(
                    done && u.pos == goal && gap.abs() < 0.0001 && u.drive_speed == 0.,
                    "{} reverse={reverse} done={done} pos={:?} gap={gap} speed={}",
                    data.id,
                    u.pos,
                    u.drive_speed
                );
            }
        }
    }

    #[test]
    fn cancelling_a_sampled_manoeuvre_brakes_along_the_actual_direction_of_travel() {
        let kind = catalog()
            .units
            .iter()
            .position(|data| data.id == "sdf_transport_truck")
            .unwrap();
        let mut preview = DrivePreview::new(kind, 1, [0., 0.], 0.);
        preview.drive_to([-60., -30.], true, Some(-1.));
        for _ in 0..HZ {
            assert!(!preview.step());
        }
        let u = preview.unit();
        let mut sampled = DrivePreview::new(kind, 1, u.pos, u.heading)
            .with_motion(u.drive_speed, u.drive_bearing);
        let start = u.pos;
        let mut stopped = preview.clone();
        stopped.stop();
        sampled.stop();
        for _ in 0..10 * HZ {
            let done = sampled.step();
            assert_eq!(done, stopped.step());
            assert_eq!(sampled.unit().pos, stopped.unit().pos);
            assert_eq!(sampled.unit().drive_speed, stopped.unit().drive_speed);
            if done {
                assert_ne!(sampled.unit().pos, start);
                assert_eq!(sampled.unit().drive_speed, 0.);
                return;
            }
        }
        panic!("preview never stopped");
    }
}
