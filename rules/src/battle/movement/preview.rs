use super::*;

/// One unit moving across a clear, paved yard. Coordinates are metres
/// relative to the yard centre and headings are in radians from +X.
#[derive(Clone, Debug, PartialEq)]
pub struct DrivePreview {
    unit: Unit,
    model_radius: f32,
}

impl DrivePreview {
    pub fn new(kind: usize, veterancy: u32, pos: Point, heading: f32) -> Self {
        Self {
            model_radius: 0.,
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

    pub fn radius(&self) -> f32 {
        traffic::radius(&self.unit).max(self.model_radius)
    }

    /// A fitted display model may be larger than its battlefield footprint.
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.model_radius = radius;
        self
    }

    /// Continue this order from the visible pose when another unit joins
    /// the yard. Retain the command and momentum, and refit any curved leg.
    pub fn resume_at(&mut self, pos: Point, heading: f32, speed: f32, bearing: f32) {
        let u = &mut self.unit;
        u.pos = pos;
        u.heading = heading;
        u.drive_speed = speed;
        u.drive_bearing = bearing;
        u.tracked_turn = None;
        u.wheel_route = None;
        u.movement_residual = [0.; 2];
    }

    pub fn done(&self) -> bool {
        self.unit.orders.is_empty() && !self.unit.braking
    }

    pub fn skip_via(&mut self) {
        if self.unit.path.len() > 1 {
            self.unit.path.remove(0);
        }
    }

    pub fn stationary(&self) -> Self {
        Self::new(
            self.unit.kind,
            self.unit.veterancy,
            self.unit.pos,
            self.unit.heading,
        )
        .with_radius(self.model_radius)
    }

    /// Advance one tick with allied traffic. Keep the slice order stable
    /// across ticks and include parked vehicles to reserve their space.
    pub fn step_together(drivers: &mut [Self]) {
        // Traffic indexes a contiguous unit slice. Move the existing routes
        // and orders into it so no per-driver buffers need to be cloned.
        let mut units: Vec<_> = drivers
            .iter_mut()
            .enumerate()
            .map(|(i, driver)| {
                driver.unit.id = i as u32 + 1;
                std::mem::take(&mut driver.unit)
            })
            .collect();
        let mut traffic = Traffic::preview(&units, drivers.iter().map(|d| d.model_radius));
        for (i, u) in units.iter_mut().enumerate() {
            Self::advance(u, &traffic);
            traffic.finish(i, u);
        }
        traffic.record_motion(&mut units);
        for (driver, unit) in drivers.iter_mut().zip(units) {
            driver.unit = unit;
        }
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
        Self::advance(&mut self.unit, &Traffic::default());
        self.done()
    }

    fn advance(u: &mut Unit, traffic: &Traffic) {
        let map = maps::driving_yard();
        u.advance_battery();
        if u.braking {
            u.brake(map, traffic);
        } else if let Some(&order) = u.orders.first() {
            if let Face(facing) = order
                && !u.data().wheeled()
            {
                if !u.turn_to_face(facing) {
                    return;
                }
            } else {
                if u.path.is_empty() {
                    u.path.push(u.pos);
                }
                u.drive(map, matches!(order, Reverse(_)), traffic);
                if !u.path.is_empty() {
                    return;
                }
            }
            u.orders.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vehicle(id: &str, x: f32, heading: f32) -> DrivePreview {
        let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
        DrivePreview::new(kind, 0, [x, 0.], heading)
    }

    fn step_without_contact(drivers: &mut [DrivePreview; 2]) {
        use glam::Vec2;
        let gap = drivers[0].radius() + drivers[1].radius();
        let offset =
            |d: &[DrivePreview; 2]| Vec2::from(d[0].unit().pos) - Vec2::from(d[1].unit().pos);
        let before = offset(drivers);
        DrivePreview::step_together(drivers);
        let delta = offset(drivers) - before;
        let t = (-before.dot(delta) / delta.length_squared().max(1e-9)).clamp(0., 1.);
        assert!((before + t * delta).length() >= gap, "hulls overlapped");
    }

    #[test]
    fn a_faster_preview_overtakes_an_ally_in_motion() {
        let mut drivers = [
            vehicle("vanguard_scout_skimmer", -200., 0.),
            vehicle("sdf_bastion_mbt", -150., 0.),
        ];
        drivers[0].drive_to([160., 0.], false, None);
        drivers[1].drive_to([100., 0.], false, None);
        let mut overtook = false;
        for _ in 0..30 * HZ {
            step_without_contact(&mut drivers);
            overtook |= drivers[0].unit().pos[0] > drivers[1].unit().pos[0] && !drivers[1].done();
            if drivers.iter().all(DrivePreview::done) {
                break;
            }
        }
        assert!(overtook);
        assert_eq!(drivers[0].unit().pos, [160., 0.]);
        assert_eq!(drivers[1].unit().pos, [100., 0.]);
    }

    #[test]
    fn head_on_previews_pass_and_return_to_the_lane() {
        for id in ["sdf_bastion_mbt", "sdf_transport_truck"] {
            let mut drivers = [vehicle(id, -100., 0.), vehicle(id, 100., PI)];
            drivers[0].drive_to([100., 0.], false, None);
            drivers[1].drive_to([-100., 0.], false, None);
            for _ in 0..40 * HZ {
                step_without_contact(&mut drivers);
                if drivers.iter().all(DrivePreview::done) {
                    break;
                }
            }
            assert_eq!(drivers[0].unit().pos, [100., 0.], "{id}");
            assert_eq!(drivers[1].unit().pos, [-100., 0.], "{id}");
        }
    }

    #[test]
    fn parked_previews_keep_their_space() {
        let mut drivers = [
            vehicle("sdf_bastion_mbt", 0., 0.),
            vehicle("sdf_transport_truck", -80., 0.),
        ];
        drivers[1].drive_to([80., 0.], false, None);
        for _ in 0..30 * HZ {
            step_without_contact(&mut drivers);
            assert_eq!(drivers[0].unit().pos, [0., 0.]);
            if drivers[1].done() {
                break;
            }
        }
        assert_eq!(drivers[1].unit().pos, [80., 0.]);
    }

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
